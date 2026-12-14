//! The answering side of a run, with the test as the app core that owns
//! the command and a caller over an in-memory pipe.

use crate::commands::CommandOutput;
use crate::model::{Peer, Permissions};
use crate::net::server::{Side, session};
use crate::net::test_support::{addr, shared};
use crate::net::{NetEvent, RemoteRun};
use crate::protocol::{PROTOCOL_VERSION, Request, Response, RunOf, read_msg, write_msg};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// A caller that has asked for a run, the run as the app core hands it
/// over, and what the server makes of the session in the end.
struct Asked {
    /// The caller's end. Held, so it never hangs up, and it reads only
    /// what a test reads.
    to: tokio::io::DuplexStream,
    serving: tokio::task::JoinHandle<anyhow::Result<()>>,
    /// Cancelled when the server lets go of the run, which stops it.
    stop: CancellationToken,
    stopped_here: CancellationToken,
}

/// The command prints more than the pipe holds, and the caller reads none.
async fn a_run_nobody_reads() -> Asked {
    let dir = tempfile::tempdir().unwrap();
    let (s, mut events) = shared(dir.path());
    let laptop = uuid::Uuid::new_v4();
    s.peers.write().await.push(Peer {
        id: laptop,
        name: "Laptop".into(),
        fingerprint: "ff".into(),
        allows: Permissions::default(),
        granted: Permissions::default(),
        last_address: None,
        via: None,
    });
    // A pipe that holds little, as a connection does whose far end is busy.
    let (mut to, mut from) = tokio::io::duplex(1024);
    let serving = tokio::spawn(async move {
        let _home = dir;
        let caller = addr("127.0.0.1:1");
        let ended = session(&s, Side::Direct, &mut from, "ff".into(), caller).await;
        ended.map(|_| ())
    });
    let hello = Request::Hello {
        id: laptop,
        name: "Laptop".into(),
        version: PROTOCOL_VERSION,
        port: 0,
        addrs: vec![],
        via: None,
    };
    write_msg(&mut to, &hello).await.unwrap();
    let _: Response = read_msg(&mut to).await.unwrap();
    let id = uuid::Uuid::from_u128(1);
    let run = Request::RunRemote {
        run: RunOf {
            project: id,
            command: id,
            chain: None,
            inputs: vec![],
        },
        files: vec![],
    };
    write_msg(&mut to, &run).await.unwrap();
    let ask = loop {
        match events.recv().await.expect("the server left") {
            NetEvent::RunRemote(ask) => break ask,
            _ => continue,
        }
    };
    let (printed, output) = tokio::sync::mpsc::channel(4);
    let (stop, stopped_here) = (CancellationToken::new(), CancellationToken::new());
    let started = RemoteRun {
        output,
        stop: stop.clone().drop_guard(),
        stopped_here: stopped_here.clone(),
    };
    ask.reply.send(Ok(started)).unwrap();
    tokio::spawn(async move {
        let text = "x".repeat(512);
        let line = || CommandOutput::Line {
            stderr: false,
            text: text.clone(),
            open: false,
        };
        while printed.send(line()).await.is_ok() {}
    });
    Asked {
        to,
        serving,
        stop,
        stopped_here,
    }
}

/// A computer that asks for a run and then reads nothing more, without
/// hanging up, must not keep the command waiting on it for good: runs of
/// one command take turns, so nobody else would get theirs.
#[tokio::test(start_paused = true)]
async fn a_caller_that_stops_reading_has_its_command_stopped() {
    let asked = a_run_nobody_reads().await;
    let stopped = tokio::time::timeout(Duration::from_secs(3600), asked.stop.cancelled());
    assert!(stopped.await.is_ok(), "the command is still running");
    let ended = asked.serving.await.unwrap().unwrap_err();
    assert_eq!(
        ended.to_string(),
        "Laptop stopped reading what its command printed, which stopped the command"
    );
}

/// This computer's user stopped the command. A caller that reads on gets
/// the rest and how it ended; one that went silent is not waited for, or
/// the command would show as running here for as long as it stays silent.
#[tokio::test(start_paused = true)]
async fn a_silent_caller_is_let_go_soon_after_its_command_is_stopped_here() {
    let asked = a_run_nobody_reads().await;
    // Long enough for the pipe to fill, and well short of the usual wait.
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(!asked.serving.is_finished());
    asked.stopped_here.cancel();
    let ended = tokio::time::timeout(Duration::from_secs(10), asked.serving);
    let ended = ended.await.expect("the caller is still waited for");
    assert_eq!(
        ended.unwrap().unwrap_err().to_string(),
        "Laptop did not take the last of what its command printed after the command was \
         stopped here"
    );
}

/// One that reads on, only slowly, gets that time once and not anew for
/// each piece it takes: there can be thousands left to hand on.
#[tokio::test(start_paused = true)]
async fn a_caller_that_reads_slowly_is_let_go_as_soon_after_the_stop() {
    let mut asked = a_run_nobody_reads().await;
    let started: Response = read_msg(&mut asked.to).await.unwrap();
    assert!(matches!(started, Response::RemoteStarted), "{started:?}");
    tokio::time::sleep(Duration::from_secs(5)).await;
    asked.stopped_here.cancel();
    let stopped = tokio::time::Instant::now();
    // Each line it takes makes room for the next to be sent.
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let took: anyhow::Result<Response> = read_msg(&mut asked.to).await;
            if took.is_err() {
                return;
            }
        }
    });
    let ended = tokio::time::timeout(Duration::from_secs(60), asked.serving);
    let ended = ended.await.expect("the caller is still waited for");
    assert!(ended.unwrap().is_err());
    assert!(
        stopped.elapsed() < Duration::from_secs(3),
        "{:?}",
        stopped.elapsed()
    );
}
