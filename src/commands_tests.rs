use super::*;
use crate::model::Os;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[test]
fn only_a_step_of_a_chain_is_told_of_its_project() {
    let folder = crate::chain::CHAIN_FOLDER;
    let gets = |env: &[(String, String)]| {
        let mut shell = std::process::Command::new("sh");
        give(&mut shell, env);
        let told = shell.get_envs().find(|(var, _)| *var == folder);
        told.map(|(_, value)| value.map(|v| v.to_owned()))
    };
    assert_eq!(gets(&[]), Some(None), "taken away");
    let here = [(folder.to_string(), "/dev/garden".to_string())];
    assert_eq!(gets(&here), Some(Some("/dev/garden".into())));
}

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
        confirm: false,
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
