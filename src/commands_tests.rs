use super::*;
use crate::model::Os;
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn cmd(line: &str, last: Option<String>) -> Command {
    Command {
        id: uuid::Uuid::new_v4(),
        label: "x".into(),
        line: line.into(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::MacOs,
        updated_at_ms: 0,
        deleted: false,
        chain: None,
        minimum_s: None,
        last_run_hash: last,
        linked_to: None,
        remote: None,
    }
}

/// How long a command may take to start, print or end before a test that
/// waits for it is taken to hang: far longer than a busy computer needs.
pub(super) const HANGS: u64 = 60;

pub(super) fn collect(rx: &mpsc::Receiver<CommandOutput>, secs: u64) -> Vec<CommandOutput> {
    let end = Instant::now() + Duration::from_secs(secs);
    let mut all = vec![];
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(o) => {
                let last = matches!(o, CommandOutput::Exited { .. } | CommandOutput::Failed(_));
                all.push(o);
                if last {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    all
}

/// What the command exited with, which is the last it says.
pub(super) fn code(got: &[CommandOutput]) -> Option<i32> {
    match got.last() {
        Some(CommandOutput::Exited { code, .. }) => *code,
        _ => panic!("it hasn't ended: {got:?}"),
    }
}

#[test]
fn hash_is_sha256_of_the_line() {
    assert_eq!(
        command_hash(&cmd("abc", None)),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn confirmation_tracks_the_line() {
    let c = cmd("make", None);
    assert!(needs_confirmation(&c));
    let ran = cmd("make", Some(command_hash(&c)));
    assert!(!needs_confirmation(&ran));
    let edited = Command {
        line: "make all".into(),
        ..ran
    };
    assert!(needs_confirmation(&edited));
}

#[test]
fn a_command_from_another_system_is_always_confirmed() {
    for os in [Os::MacOs, Os::Windows, Os::Linux] {
        let mut c = cmd("make", None);
        c.created_on = os;
        c.last_run_hash = Some(command_hash(&c));
        assert_eq!(must_confirm(&c), os != Os::current(), "{os:?}");
    }
}

#[cfg(unix)]
#[test]
fn streams_output_then_exit_code() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    run("echo hi; echo oops >&2", dir.path(), &[], tx).unwrap();
    let got = collect(&rx, HANGS);
    assert!(got.contains(&CommandOutput::Line {
        stderr: false,
        text: "hi".into(),
        open: false,
    }));
    assert!(got.contains(&CommandOutput::Line {
        stderr: true,
        text: "oops".into(),
        open: false,
    }));
    assert_eq!(code(&got), Some(0));
}

/// A script of several lines, saved as the command box leaves it: what
/// one line sets is there on the next, and a here-document can end it.
#[test]
fn the_lines_of_a_command_run_as_one_script() {
    let dir = tempfile::tempdir().unwrap();
    for f in ["a.txt", "b.txt", "c.md"] {
        std::fs::write(dir.path().join(f), "").unwrap();
    }
    let line = if cfg!(windows) {
        "$count = @(Get-ChildItem -Filter *.txt).Count\n\
         Write-Output \"Looks like $count text files are present.\""
    } else {
        "count=$(ls | grep -c '\\.txt$')\n\
         cat <<EOF\n\
         Looks like $count text files are present.\n\
         EOF"
    };
    let (tx, rx) = mpsc::channel();
    run(line, dir.path(), &[], tx).unwrap();
    let got = collect(&rx, HANGS);
    let said = CommandOutput::Line {
        stderr: false,
        text: "Looks like 2 text files are present.".into(),
        open: false,
    };
    assert!(got.contains(&said), "{got:?}");
    assert_eq!(code(&got), Some(0));
}

#[cfg(unix)]
#[test]
fn reports_exit_code() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    run("exit 3", dir.path(), &[], tx).unwrap();
    assert_eq!(code(&collect(&rx, HANGS)), Some(3));
}

#[cfg(unix)]
#[test]
fn runs_in_the_given_folder() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    run("pwd -P", dir.path(), &[], tx).unwrap();
    let want = dir.path().canonicalize().unwrap().display().to_string();
    let got = collect(&rx, HANGS);
    assert!(got.contains(&CommandOutput::Line {
        stderr: false,
        text: want,
        open: false,
    }));
}

#[cfg(unix)]
#[test]
fn stop_kills_children_too() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    // It lasts longer than the test waits, so only Stop can end it in time.
    let line = "echo up; sleep 300; echo unreachable";
    let running = run(line, dir.path(), &[], tx).unwrap();
    // Past anything a start-up file of the shell says on a busy computer.
    let up = |o: &CommandOutput| matches!(o, CommandOutput::Line { text, .. } if text == "up");
    while !up(&rx.recv_timeout(Duration::from_secs(HANGS)).unwrap()) {}
    running.stop();
    let got = collect(&rx, HANGS);
    assert_eq!(code(&got), None, "{got:?}");
    assert!(!got.iter().any(|o| matches!(o, CommandOutput::Line { .. })));
}

#[cfg(unix)]
#[test]
fn invalid_utf8_does_not_end_the_stream() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    run("printf 'bad\\377\\r\\n'; echo after", dir.path(), &[], tx).unwrap();
    let got = collect(&rx, HANGS);
    assert!(
        got.contains(&CommandOutput::Line {
            stderr: false,
            text: "bad\u{fffd}".into(),
            open: false,
        }),
        "{got:?}"
    );
    assert!(got.contains(&CommandOutput::Line {
        stderr: false,
        text: "after".into(),
        open: false,
    }));
    assert_eq!(code(&got), Some(0));
}

#[cfg(unix)]
#[test]
fn stop_works_while_a_background_child_holds_the_pipes() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    // It lasts longer than the test waits, so only Stop can end it in time.
    let running = run("sleep 300 & echo started", dir.path(), &[], tx).unwrap();
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(HANGS)),
        Ok(CommandOutput::Line { .. })
    ));
    // Until the shell itself is gone, which leaves the child with the pipes.
    let end = Instant::now() + Duration::from_secs(HANGS);
    // SAFETY: signal 0 only asks whether the process is there.
    while unsafe { libc::kill(running.pid as i32, 0) } == 0 {
        assert!(Instant::now() < end, "the shell never ended");
        std::thread::sleep(Duration::from_millis(10));
    }
    running.stop();
    let got = collect(&rx, HANGS);
    assert!(
        matches!(got.last(), Some(CommandOutput::Exited { .. })),
        "{got:?}"
    );
}

#[cfg(windows)]
#[test]
fn stop_ends_what_the_shell_started_on_windows() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    // ping is a child process holding the inherited stderr pipe, as a dev
    // server would; killing only PowerShell would leave it running. It lasts
    // longer than the test waits, so only Stop can end it in time.
    let line = "Write-Output started; ping -n 300 127.0.0.1 > $null";
    let running = run(line, dir.path(), &[], tx).unwrap();
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(HANGS)),
        Ok(CommandOutput::Line { .. })
    ));
    running.stop();
    let got = collect(&rx, HANGS);
    // Not a code, which would read as the command's own.
    assert_eq!(code(&got), None, "{got:?}");
}

#[test]
fn missing_folder_fails_clearly() {
    let dir = tempfile::tempdir().unwrap();
    let gone = dir.path().join("gone");
    let (tx, rx) = mpsc::channel();
    let err = run("echo hi", &gone, &[], tx).err().unwrap();
    assert_eq!(
        err.to_string(),
        format!(
            "The primary folder {} does not exist on this computer.",
            gone.display()
        )
    );
    assert!(rx.try_recv().is_err());
    let told = for_asker(&err.context("It broke"));
    assert!(!told.contains("gone") && told.contains("primary folder"));
}

/// The system's own words for it name neither the script nor a remedy.
#[test]
fn a_script_no_shell_can_read_fails_clearly() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    let err = run("echo hi\0", dir.path(), &[], tx).err().unwrap();
    assert_eq!(
        err.to_string(),
        "Its script holds U+0000, a character that doesn't show and that no shell can read. \
         Remove it, or type the script again."
    );
    assert!(rx.try_recv().is_err());
}

#[cfg(unix)]
#[test]
fn input_values_arrive_exactly_as_typed() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    let value = "it's \"done\" `date` $HOME \\n;\nsecond line";
    let env = [("INPUT_NOTES".to_string(), value.to_string())];
    run("printf '%s\\n' \"$INPUT_NOTES\"", dir.path(), &env, tx).unwrap();
    let got = collect(&rx, HANGS);
    let lines: Vec<&str> = got
        .iter()
        .filter_map(|o| match o {
            CommandOutput::Line { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(lines.join("\n"), value, "{got:?}");
}

#[cfg(unix)]
#[test]
fn the_shell_is_shell_then_the_login_shell_then_sh() {
    let some = |s: &str| Some(std::ffi::OsString::from(s));
    assert_eq!(
        choose_shell(some("/bin/fish"), || some("/bin/bash")),
        "/bin/fish"
    );
    // An app opened outside a session may have an empty or no $SHELL.
    assert_eq!(choose_shell(some(""), || some("/bin/bash")), "/bin/bash");
    assert_eq!(choose_shell(None, || some("/bin/bash")), "/bin/bash");
    assert_eq!(choose_shell(None, || None), "/bin/sh");
}

#[cfg(unix)]
#[test]
fn the_user_database_names_the_shell_by_its_full_path() {
    // A container may run as a user the database doesn't list.
    if let Some(shell) = passwd_shell() {
        assert!(std::path::Path::new(&shell).is_absolute(), "{shell:?}");
    }
}
