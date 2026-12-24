//! What Windows PowerShell would hand a program in pieces, what a batch
//! file would read as an instruction of its own, and what a program that
//! reads text in the computer's code page would get as either: a
//! computer that runs Windows takes no such value from another one,
//! whatever its script does with it.
#![cfg(windows)]

use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::code_page::{ascii_for, named};
use project_transfer::command_text::CommandText;
use project_transfer::core::RunStatus;
use project_transfer::input_types::{InputType, TypedInput};

/// A character that this computer's code page hands a program as `to`.
/// None where it has every character, or nothing like that one.
fn like(to: char) -> Option<char> {
    ('\u{80}'..='\u{FFFF}').find(|c| ascii_for(*c) == Some(to))
}

#[test]
fn a_windows_host_takes_no_value_that_powershell_would_split() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    // Any text, so no type of its own stands in a value's way.
    let say = pair.offered_with(garden, CommandText::new("Say", "\"said $INPUT_MESSAGE\""));

    // Each refusal differs from the one before, so that none is read twice.
    for (value, why) in [
        ("x\\\" --amend \\\"y", "Message can't hold a double quote"),
        ("1.2\\", "Message can't end with a backslash"),
        ("it\"s", "Message can't hold a double quote"),
    ] {
        pair.run(garden, say, &[("INPUT_MESSAGE", value)]);
        let refusal = format!("`Say` did not run: {why}");
        wait(&pair.sandbox, "the host's refusal", |s| {
            s.remote_runs
                .get(&(pair.host_id, garden, say))
                .is_some_and(|r| matches!(&r.status, RunStatus::Failed(t) if t.contains(&refusal)))
        });
        let run = pair.finished(say);
        assert!(run.lines.is_empty(), "{value:?} ran: {run:?}");
    }
    // Nothing ran on the host, and what it says of it holds no value.
    assert!(pair.host.state().command_runs.is_empty());
    assert!(!said(&pair.host, "amend"));

    pair.run(garden, say, &[("INPUT_MESSAGE", "Fix the login page")]);
    wait(&pair.sandbox, "the run that fits to end", |s| {
        s.remote_runs
            .get(&(pair.host_id, garden, say))
            .is_some_and(|r| r.status == RunStatus::Exited(Some(0)))
    });
    let run = pair.finished(say);
    assert_eq!(printed(&run), [(false, "said Fix the login page")]);
}

/// The script here starts no batch file, which the host can't know: it
/// turns these away for every command.
#[test]
fn a_windows_host_takes_no_value_that_a_batch_file_would_read_as_its_own() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let say = pair.offered_with(garden, CommandText::new("Say", "\"said $INPUT_MESSAGE\""));

    // Each refusal differs from the one before, so that none is read twice.
    for (value, read) in [
        ("R&D", '&'),
        ("a|b", '|'),
        ("a<b", '<'),
        ("a -> b", '>'),
        ("50% done", '%'),
        ("a!OS!b", '!'),
    ] {
        pair.run(garden, say, &[("INPUT_MESSAGE", value)]);
        let refusal = format!("`Say` did not run: Message can't hold `{read}`: ");
        wait(&pair.sandbox, "the host's refusal", |s| {
            s.remote_runs
                .get(&(pair.host_id, garden, say))
                .is_some_and(|r| matches!(&r.status, RunStatus::Failed(t) if t.contains(&refusal)))
        });
        let run = pair.finished(say);
        assert!(run.lines.is_empty(), "{value:?} ran: {run:?}");
    }
    assert!(pair.host.state().command_runs.is_empty());

    // What `cmd.exe` leaves alone still goes through.
    pair.run(garden, say, &[("INPUT_MESSAGE", "Fix (a), b; c=d")]);
    wait(&pair.sandbox, "the run that fits to end", |s| {
        s.remote_runs
            .get(&(pair.host_id, garden, say))
            .is_some_and(|r| r.status == RunStatus::Exited(Some(0)))
    });
    let run = pair.finished(say);
    assert_eq!(printed(&run), [(false, "said Fix (a), b; c=d")]);
}

/// The host asks its own code page what each character becomes, so the
/// look-alikes here are whichever it has: on a computer that has none
/// for a quote, there is nothing to turn away.
#[test]
fn a_windows_host_takes_no_value_that_its_code_page_would_split() {
    let Some(quote) = like('"') else {
        return;
    };
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let say = pair.offered_with(garden, CommandText::new("Say", "\"said $INPUT_MESSAGE\""));
    let path = TypedInput {
        var: "INPUT_ARCHIVE".into(),
        kind: InputType::builtin("path"),
    };
    let list = CommandText::new("List", "\"listed $INPUT_ARCHIVE\"").typed(vec![path]);
    let list = pair.offered_with(garden, list);
    let refused = |command, var: &str, value: String, why: String| {
        pair.run(garden, command, &[(var, &value)]);
        wait(&pair.sandbox, "the host's refusal", |s| {
            s.remote_runs
                .get(&(pair.host_id, garden, command))
                .is_some_and(|r| matches!(&r.status, RunStatus::Failed(t) if t.contains(&why)))
        });
        let run = pair.finished(command);
        assert!(run.lines.is_empty(), "{value:?} ran: {run:?}");
    };

    let hold = format!("`Say` did not run: Message can't hold {}: ", named(quote));
    refused(
        say,
        "INPUT_MESSAGE",
        format!("a{quote} --amend {quote}b"),
        hold,
    );
    if let Some(slash) = like('\\') {
        let end = format!(
            "`Say` did not run: Message can't end with {}: ",
            named(slash)
        );
        refused(say, "INPUT_MESSAGE", format!("my notes{slash}"), end);
    }
    // A path that only such a program reads as one out of the folder.
    if let (Some(dot), Some(slash)) = (like('.'), like('/')) {
        let out = "`List` did not run: Archive, as some programs on the computer that runs \
                   this command get it, must be a path in the project folder";
        let value = format!("{dot}{dot}{slash}{dot}{dot}{slash}keys.tar");
        refused(list, "INPUT_ARCHIVE", value, out.to_string());
    }
    assert!(pair.host.state().command_runs.is_empty());
    assert!(!said(&pair.host, "amend"));

    // A letter with an accent is no look-alike of anything a program
    // reads as its own, whatever the code page makes of it.
    pair.run(garden, say, &[("INPUT_MESSAGE", "Fix the caf\u{E9} page")]);
    wait(&pair.sandbox, "the run that fits to end", |s| {
        s.remote_runs
            .get(&(pair.host_id, garden, say))
            .is_some_and(|r| r.status == RunStatus::Exited(Some(0)))
    });
}

/// The copy would have one odd name in the run's folder. A program that
/// reads its path in the code page would open a path that climbs out.
#[test]
fn a_windows_host_takes_no_file_whose_name_its_code_page_makes_a_path_of() {
    let (Some(dot), Some(slash)) = (like('.'), like('\\')) else {
        return;
    };
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let notes = TypedInput {
        var: "INPUT_NOTES".into(),
        kind: InputType::builtin("file"),
    };
    let show = CommandText::new("Show", "Get-Content -LiteralPath $INPUT_NOTES");
    let show = pair.offered_with(garden, show.typed(vec![notes]));
    let name = format!("a{slash}{dot}{dot}{slash}{dot}{dot}{slash}keys.txt");
    let file = ds.path().join(&name);
    std::fs::write(&file, "notes\n").unwrap();

    let files = vec![("INPUT_NOTES".to_string(), vec![file])];
    pair.run_with_files(garden, show, &[("INPUT_NOTES", "")], files);
    let why = format!(
        "`Show` did not run. INPUT_NOTES: `{name}` has a slash in its name, as some programs on"
    );
    wait(&pair.sandbox, "the host's refusal", |s| {
        let run = s.remote_runs.get(&(pair.host_id, garden, show));
        run.is_some_and(|r| matches!(&r.status, RunStatus::Failed(t) if t.contains(&why)))
            || s.activity.iter().any(|l| l.text.contains(&why))
    });
    // Nothing was kept for it, and nothing ran.
    assert!(!dh.path().join("home").join("run-files").exists());
    assert!(pair.host.state().command_runs.is_empty());
}
