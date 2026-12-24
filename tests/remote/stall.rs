//! A computer that goes silent while a command runs for it: suspended,
//! asleep or off the network, it reads nothing and never hangs up. The
//! command's own computer must not be left with a run it can't end.
#![cfg(unix)]

use crate::core_support::{NONE, start, start_with_api, wait, wait_soon};
use crate::remote_support::*;
use project_transfer::commands::command_hash;
use project_transfer::core::{Action, AppCore, RunStatus};
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Passes bytes between whoever connects and port `to` until `silent` is
/// set. From then on nothing moves and nothing closes.
fn wire(to: u16, silent: Arc<AtomicBool>) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for from in listener.incoming().flatten() {
            let Ok(there) = TcpStream::connect(("127.0.0.1", to)) else {
                continue;
            };
            let ways = [
                (from.try_clone().unwrap(), there.try_clone().unwrap()),
                (there, from),
            ];
            for (a, b) in ways {
                let silent = silent.clone();
                std::thread::spawn(move || pass(a, b, &silent));
            }
        }
    });
    port
}

fn pass(mut a: TcpStream, mut b: TcpStream, silent: &AtomicBool) {
    a.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
    let mut buf = [0u8; 16 * 1024];
    loop {
        if silent.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        match a.read(&mut buf) {
            Ok(0) => {
                let _ = b.shutdown(Shutdown::Write);
                return;
            }
            Ok(n) if b.write_all(&buf[..n]).is_err() => return,
            Ok(_) => {}
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => {
                let _ = b.shutdown(Shutdown::Both);
                return;
            }
        }
    }
}

/// A host and a sandbox that reaches it only through `wire`.
fn paired_through_a_wire(dh: &Path, ds: &Path, silent: Arc<AtomicBool>) -> Pair {
    wired(start(dh), start(ds), silent)
}

fn wired(host: AppCore, sandbox: AppCore, silent: Arc<AtomicBool>) -> Pair {
    let through = wire(host.port(), silent);
    let (host_id, sandbox_id) = (host.state().me.id, sandbox.state().me.id);
    sandbox.act(Action::AddByAddress(format!("127.0.0.1:{through}")));
    wait(&sandbox, "the host to be found", |s| {
        s.discovered.iter().any(|d| d.id == host_id)
    });
    let found = sandbox.state().discovered.clone();
    let target = found.into_iter().find(|d| d.id == host_id).unwrap();
    sandbox.act(Action::Pair {
        target,
        requested: NONE,
        offered: NONE,
    });
    wait(&host, "the pairing prompt", |s| s.pair_prompt.is_some());
    host.act(Action::AnswerPair(Some(NONE)));
    wait(&sandbox, "the code to confirm", |s| {
        s.pairing.as_ref().is_some_and(|p| p.code.is_some())
    });
    sandbox.act(Action::ConfirmPairCode(true));
    wait(&sandbox, "the host to be paired", |s| {
        s.peer(host_id).is_some()
    });
    wait(&host, "the host to list the sandbox", |s| {
        s.peer(sandbox_id).is_some()
    });
    Pair {
        host,
        sandbox,
        host_id,
        sandbox_id,
    }
}

#[test]
fn the_host_stops_a_command_whose_asker_went_silent_and_runs_it_again() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let silent = Arc::new(AtomicBool::new(false));
    let pair = paired_through_a_wire(dh.path(), ds.path(), silent.clone());
    let garden = project(&pair.host, dh.path(), "garden");
    // Prints without end, as a build or a server's log does, only faster.
    let chatty = pair.offered(garden, "Chatty", "exec yes 0123456789012345678901234567890");
    pair.run(garden, chatty, &[]);
    let key = (pair.host_id, garden, chatty);
    wait(&pair.sandbox, "the first lines", |s| {
        s.remote_runs.get(&key).is_some_and(|r| r.lines.len() > 100)
    });

    silent.store(true, Ordering::SeqCst);
    // Long enough for what was on its way to fill up, so the command
    // waits to print.
    std::thread::sleep(Duration::from_secs(1));
    pair.host.act(Action::StopCommand(chatty));
    let status = |s: &project_transfer::core::UiState| s.command_runs[&chatty].status.clone();
    wait_soon(&pair.host, "the command to show as stopped", |s| {
        status(s) == RunStatus::Exited(None)
    });

    // Its turn is over too: the host's user runs it, having read it.
    let hash = {
        let s = pair.host.state();
        let p = s.project(garden).unwrap();
        command_hash(p.commands.iter().find(|c| c.id == chatty).unwrap())
    };
    pair.host.act(Action::RunCommand(
        garden,
        chatty,
        Some(hash),
        vec![],
        vec![],
    ));
    wait_soon(&pair.host, "the command to run for its own user", |s| {
        status(s) == RunStatus::Running
    });
    pair.host.act(Action::StopCommand(chatty));
    wait(&pair.host, "that run to stop", |s| {
        status(s) == RunStatus::Exited(None)
    });
}

/// The time a program allows is all it waits, whatever keeps the other
/// computer: it may have a time of its own for the call, a little longer.
#[test]
fn a_program_is_answered_within_its_time_when_the_host_has_gone_silent() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let silent = Arc::new(AtomicBool::new(false));
    let pair = wired(start(dh.path()), start_with_api(ds.path()), silent.clone());
    let garden = project(&pair.host, dh.path(), "garden");
    let token = pair.offered(garden, "Token", "echo token");
    let api = crate::api_support::api(&pair.sandbox);
    let host = pair.host.state().me.name.clone();
    silent.store(true, Ordering::SeqCst);

    // By id only the host is asked, which says nothing.
    let asked = std::time::Instant::now();
    let (status, said) = api.run(serde_json::json!({ "command": token, "timeout_seconds": 2 }));
    assert_eq!(status, 504, "{said}");
    assert_eq!(
        said["error"],
        format!(
            "{host} hadn't answered when your 2 seconds ran out, so `Token` never ran. Check \
             that {host} is on with Project Transfer open, or allow more time with \
             \"timeout_seconds\"."
        )
    );
    // By name every paired computer is asked first, the silent one too.
    let (status, said) = api.run(serde_json::json!({ "command": "Token", "timeout_seconds": 2 }));
    assert_eq!(status, 504, "{said}");
    assert_eq!(
        said["error"],
        "The paired computers hadn't all said what they run when your 2 seconds ran out, so \
         `Token` never ran. Give the command's id or name its computer with \"computer\", \
         which asks that computer alone, or allow more time with \"timeout_seconds\"."
    );
    assert!(
        asked.elapsed() < Duration::from_secs(7),
        "{:?}",
        asked.elapsed()
    );
    assert!(pair.host.state().command_runs.is_empty(), "something ran");
}

/// A computer that is off is waited for once, by whoever asks first,
/// however little time that program had: the next is not held up by it.
#[test]
fn a_silent_computer_is_left_alone_after_a_program_in_a_hurry_asked_it() {
    let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let (dh, ds, dl) = (dirs[0].path(), dirs[1].path(), dirs[2].path());
    let silent = Arc::new(AtomicBool::new(false));
    let pair = wired(start(dh), start_with_api(ds), silent.clone());
    let laptop = another(&pair.sandbox, dl);
    let notes = project(&laptop, dl, "notes");
    let other = command(&laptop, notes, "Other", "echo from the laptop");
    let allow = vec![pair.sandbox_id];
    laptop.act(Action::AllowRemoteRuns(notes, other, allow));
    laptop.settle();
    let api = crate::api_support::api(&pair.sandbox);
    silent.store(true, Ordering::SeqCst);

    let ask = serde_json::json!({ "command": "Other", "timeout_seconds": 2 });
    let (status, said) = api.run(ask.clone());
    assert_eq!(status, 504, "the host was not waited for: {said}");
    // The host's time to answer is over, though the program left earlier.
    std::thread::sleep(Duration::from_secs(4));
    let (status, said) = api.run(ask);
    assert_eq!(status, 200, "the host was waited for again: {said}");
    // It started within that program's two seconds, so nobody was waited
    // for. Whether it also ended within them is up to how busy this
    // computer is: a program with time enough gets what it prints.
    let unhurried = serde_json::json!({ "command": "Other", "timeout_seconds": 60 });
    let (status, said) = api.run(unhurried);
    assert_eq!(status, 200, "{said}");
    assert_eq!(said["stdout"], "from the laptop\n", "{said}");
}
