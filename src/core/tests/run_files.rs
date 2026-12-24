//! Files chosen for a command that runs on this computer, and what the
//! host makes of a run that should have brought files and didn't.

use super::paired::{id, pair};
use super::*;
use crate::command_text::CommandText;
use crate::commands::command_hash;
use crate::core::remote_checks::{Allowed, Asker};
use crate::input_types::{InputType, TypedInput};
use crate::model::{Command, ProjectId};
use crate::protocol::{RunOf, SentFile};

/// `c` as a paired computer that may run it on Desk.
fn allowed(f: &Fixture, c: &Command) -> Allowed {
    Allowed {
        command: c.clone(),
        steps: None,
        project: f.project(),
        cwd: f.folder("app"),
        me: "Desk".into(),
    }
}

fn typed(var: &str, id: &str) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    }
}

/// A command that takes one file for its notes and any number of shots.
fn publish(f: &Fixture) -> (ProjectId, Command) {
    let p = f.create("Garden", "app");
    #[cfg(unix)]
    let line = "cat \"$INPUT_NOTES\"; ls \"$INPUT_SHOTS\"; echo \"$INPUT_NOTES\"";
    // PowerShell, where the app lets `$INPUT_NOTES` stand for the variable.
    #[cfg(windows)]
    let line = "Get-Content -LiteralPath $INPUT_NOTES; \
                Get-ChildItem -LiteralPath $INPUT_SHOTS -Name; $INPUT_NOTES";
    let text = CommandText::new("Publish", line).typed(vec![
        typed("INPUT_NOTES", "file"),
        typed("INPUT_SHOTS", "files"),
    ]);
    f.act(Action::AddCommand(p.id, text));
    (p.id, f.project().commands[0].clone())
}

fn run_files(f: &Fixture) -> PathBuf {
    f.dir.path().join("home").join("run-files")
}

#[test]
fn a_command_here_gets_copies_of_the_files_chosen_for_it() {
    let f = Fixture::new();
    let (p, c) = publish(&f);
    let work = f.dir.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let notes = work.join("notes.md");
    std::fs::write(&notes, "ready\n").unwrap();
    // Its own user's files keep the names they have, on Windows too.
    let shot = work.join("Q&A 100%.png");
    std::fs::write(&shot, [1u8, 2, 3]).unwrap();
    let files = vec![
        ("INPUT_NOTES".to_string(), vec![notes.clone()]),
        ("INPUT_SHOTS".to_string(), vec![shot]),
    ];
    let hash = Some(command_hash(&c));
    f.act(Action::RunCommand(p, c.id, hash, vec![], files));
    wait_until(&f.core, "the command to end", |s| {
        s.command_runs
            .get(&c.id)
            .is_some_and(|r| r.status != RunStatus::Running)
    });
    let run = f.core.state().command_runs[&c.id].clone();
    assert_eq!(run.status, RunStatus::Exited(Some(0)), "{:?}", run.lines);
    let lines: Vec<&str> = run.lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(lines[..2], ["ready", "Q&A 100%.png"]);
    let copy = PathBuf::from(lines[2]);
    assert!(copy.starts_with(run_files(&f)), "{copy:?}");
    assert!(copy.ends_with(Path::new("1").join("notes.md")), "{copy:?}");
    // Gone once the run is over; the file chosen is as it was.
    wait_until(&f.core, "the copy to go", |_| !copy.exists());
    assert_eq!(std::fs::read_to_string(&notes).unwrap(), "ready\n");
}

#[test]
fn a_command_here_does_not_start_without_the_files_it_takes() {
    let f = Fixture::new();
    let (p, c) = publish(&f);
    let gone = f.dir.path().join("gone.md");
    let hash = Some(command_hash(&c));
    let files = vec![("INPUT_NOTES".to_string(), vec![gone.clone()])];
    f.act(Action::RunCommand(p, c.id, hash, vec![], files));
    let said = format!(
        "`Publish` did not run. INPUT_NOTES: There is no file at `{}`.",
        gone.display()
    );
    // Looked at in a task of its own.
    wait_until(&f.core, "the run to be turned down", |s| {
        s.activity.last().is_some_and(|l| l.text == said)
    });
    assert!(f.core.state().command_runs.is_empty());
    assert!(!run_files(&f).exists());
}

/// The computer that runs the command decides, whatever the one that asks
/// let through.
#[test]
fn a_file_from_another_computer_has_no_name_a_batch_file_would_run() {
    let (f, laptop) = (Fixture::new(), Fixture::new());
    pair(&f, &laptop, None, None);
    let (p, c) = publish(&f);
    f.act(Action::AllowRemoteRuns(p, c.id, vec![id(&laptop)]));
    let who = Asker {
        id: id(&laptop),
        name: "Laptop",
    };
    let run = RunOf {
        project: p,
        command: c.id,
        chain: None,
        inputs: vec![
            ("INPUT_NOTES".to_string(), String::new()),
            ("INPUT_SHOTS".to_string(), String::new()),
        ],
    };
    let room = |var: &str, name: &str| {
        let notes = SentFile {
            var: "INPUT_NOTES".into(),
            name: "notes.md".into(),
            size: 0,
        };
        let shot = SentFile {
            var: var.into(),
            name: name.into(),
            size: 0,
        };
        let sent = match var {
            "INPUT_NOTES" => vec![shot],
            _ => vec![notes, shot],
        };
        let runtime = f.core.runtime.as_ref().unwrap();
        runtime.block_on(f.core.core.room_for(&who, &run, &sent))
    };
    for var in ["INPUT_NOTES", "INPUT_SHOTS"] {
        assert!(room(var, "Fix (a), b=c.md").is_ok());
        for name in ["a&ver&.txt", "%OS%.txt", "a!OS!b.txt"] {
            // Only Windows has such files.
            assert_eq!(room(var, name).is_err(), cfg!(windows), "{var} {name}");
        }
    }
}

#[test]
fn a_run_that_brought_no_files_gets_an_empty_folder_or_is_turned_away() {
    let f = Fixture::new();
    let (_, c) = publish(&f);
    let core = &f.core.core;
    let blank = |var: &str| (var.to_string(), String::new());

    // A file input with no file, or text where the file should be, comes
    // from a form that is older than the command, on a computer that may
    // have this very version.
    const NONE: &str = "`Publish` on Desk takes files for Notes, and none came with the run. \
                        What it asks for may have just changed, so run it again and choose the \
                        files. If it doesn't ask for files then, update Project Transfer on \
                        this computer.";
    let inputs = [blank("INPUT_NOTES"), blank("INPUT_SHOTS")];
    let refused = core
        .folder_for(&allowed(&f, &c), &inputs, &mut None)
        .unwrap_err();
    assert_eq!(refused.theirs, NONE);
    let typed = [("INPUT_NOTES".to_string(), "/etc/hosts".to_string())];
    let refused = core
        .folder_for(&allowed(&f, &c), &typed, &mut None)
        .unwrap_err();
    assert_eq!(refused.theirs, NONE);

    // An input that takes any number may get none.
    let only_shots = Command {
        line: "ls \"$INPUT_SHOTS\"".into(),
        ..c.clone()
    };
    // Unless it must have at least one.
    let mut needs_shots = only_shots.clone();
    let shots = &mut needs_shots.input_types[1].kind;
    *shots = shots.clone().required();
    let refused = core
        .folder_for(
            &allowed(&f, &needs_shots),
            &[blank("INPUT_SHOTS")],
            &mut None,
        )
        .unwrap_err();
    assert_eq!(refused.theirs, NONE.replace("Notes", "Shots"));
    assert_eq!(
        refused.ours.as_deref(),
        Some(
            "it asked to run `Publish` without the files Shots takes. The command may have \
             changed since that computer read it, or its copy of Project Transfer may be older."
        )
    );

    let mut files = None;
    core.folder_for(
        &allowed(&f, &only_shots),
        &[blank("INPUT_SHOTS")],
        &mut files,
    )
    .unwrap();
    let folder = files.expect("an empty folder");
    let values = folder.values();
    assert_eq!(values[0].0, "INPUT_SHOTS");
    let at = PathBuf::from(&values[0].1);
    assert_eq!(at.read_dir().unwrap().count(), 0);
    let record = PastRun::here(f.project().id, c.id, "You".into(), &values, Some(&folder));
    assert!(record.parameters.is_empty(), "kept the temporary path");
    drop(folder);
    assert!(!at.exists());
}

#[test]
fn a_copy_stopped_before_it_ends_starts_nothing_and_leaves_nothing() {
    let f = Fixture::new();
    let (_, c) = publish(&f);
    let work = f.dir.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let notes = work.join("notes.md");
    std::fs::write(&notes, "ready\n").unwrap();
    let files = vec![("INPUT_NOTES".to_string(), vec![notes])];
    let (core, id) = (f.core.core.clone(), c.id);
    let stop = tokio_util::sync::CancellationToken::new();
    stop.cancel();
    let runtime = f.core.runtime.as_ref().unwrap();
    let copied = runtime.block_on(async move { core.files_here(id, &c, &files, &stop).await });
    assert!(copied.unwrap().is_none());
    let run = f.core.state().command_runs[&id].clone();
    assert_eq!(run.sending, Some((0, 6)), "it showed what it was to copy");
    // Nothing waits for the copy under way, whose folder goes when it ends.
    wait_until(&f.core, "its folder to go", |_| {
        std::fs::read_dir(run_files(&f)).is_ok_and(|d| d.count() == 0)
    });
}

#[test]
fn stop_ends_a_run_here_while_its_files_copy_or_once_it_started() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    #[cfg(unix)]
    let line = "cat \"$INPUT_NOTES\"; sleep 300";
    #[cfg(windows)]
    let line = "Get-Content -LiteralPath $INPUT_NOTES; Start-Sleep 300";
    let text = CommandText::new("Slow", line).typed(vec![typed("INPUT_NOTES", "file")]);
    f.act(Action::AddCommand(p.id, text));
    let c = f.project().commands[0].clone();
    let notes = f.dir.path().join("notes.md");
    std::fs::write(&notes, "ready\n").unwrap();
    let files = vec![("INPUT_NOTES".to_string(), vec![notes])];
    let hash = Some(command_hash(&c));
    // Whichever comes first, Stop or the end of the copy, it ends stopped.
    f.act(Action::RunCommand(p.id, c.id, hash, vec![], files));
    f.act(Action::StopCommand(c.id));
    wait_until(&f.core, "the run to stop", |s| {
        s.command_runs
            .get(&c.id)
            .is_some_and(|r| r.status != RunStatus::Running)
    });
    let run = f.core.state().command_runs[&c.id].clone();
    assert_eq!(run.status, RunStatus::Exited(None), "{run:?}");
    assert_eq!(run.sending, None);
    wait_until(&f.core, "its files to go", |_| {
        std::fs::read_dir(run_files(&f)).is_ok_and(|d| d.count() == 0)
    });
    assert!(
        f.core
            .state()
            .activity
            .iter()
            .any(|l| l.text.starts_with("`Slow` was stopped")),
        "{:?}",
        f.core.state().activity
    );
}

/// Found once it is copied, not when it is looked at, which never opens a
/// file: and still before the command starts.
#[cfg(unix)]
#[test]
fn a_file_that_cant_be_read_keeps_the_command_from_starting() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let (p, c) = publish(&f);
    let notes = f.dir.path().join("notes.md");
    std::fs::write(&notes, "ready\n").unwrap();
    std::fs::set_permissions(&notes, std::fs::Permissions::from_mode(0o000)).unwrap();
    let files = vec![("INPUT_NOTES".to_string(), vec![notes.clone()])];
    let hash = Some(command_hash(&c));
    f.act(Action::RunCommand(p, c.id, hash, vec![], files));
    let start = format!(
        "`Publish` did not run: `{}` couldn't be copied: ",
        notes.display()
    );
    wait_until(&f.core, "the run to be turned down", |s| {
        s.activity
            .last()
            .is_some_and(|l| l.text.starts_with(&start))
    });
    let run = f.core.state().command_runs[&c.id].clone();
    assert!(matches!(run.status, RunStatus::Failed(_)), "{run:?}");
    assert!(run.lines.is_empty(), "nothing ran");
    wait_until(&f.core, "its folder to go", |_| {
        std::fs::read_dir(run_files(&f)).is_ok_and(|d| d.count() == 0)
    });
}
