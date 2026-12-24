//! Chains end to end: one computer runs a chain another keeps, with every
//! command in it, though it may run none of them alone.

use crate::chain_support::{again, chain, group, here, on, step, untimed};
use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::chain::{Until, When};
use project_transfer::command_text::CommandText;
use project_transfer::core::RunStatus;
use project_transfer::input_types::{InputType, TypedInput};

fn typed(var: &str, id: &str) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    }
}

#[test]
fn a_computer_runs_a_chain_whose_commands_it_can_not_run_alone() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let half = here("printf half", "[Console]::Write('half')");
    let build = format!("echo built; {half}");
    let build = command(&pair.host, garden, "Build", &build);
    let deploy = here(
        "echo deployed >&2; exit 3",
        "[Console]::Error.WriteLine('deployed'); exit 3",
    );
    let deploy = command(&pair.host, garden, "Deploy", deploy);
    let notify = command(&pair.host, garden, "Notify", "echo notified");
    let steps = chain([
        step(build),
        group("Ship", [step(deploy), step(build)]),
        on(When::AnyFailed, step(notify)),
    ]);
    let release = pair.offered_chain(garden, "Release", steps);

    // The chain is all the sandbox is told of, with what each step runs.
    let known = pair.sandbox.state().remote_commands[&pair.host_id].clone();
    assert_eq!(known.len(), 1);
    assert_eq!(
        (known[0].label.as_str(), known[0].line.as_str()),
        ("Release", "")
    );
    let outline = known[0].chain.as_ref().unwrap();
    assert_eq!(outline.chain.numbered().len(), 4);

    pair.run(garden, release, &[]);
    let run = pair.finished(release);
    // As the first step that failed did.
    assert_eq!(run.status, RunStatus::Exited(Some(3)));
    // A step that ends in the middle of a line has it to itself.
    let lines: Vec<_> = printed(&run)
        .into_iter()
        .map(|(stderr, text)| (stderr, untimed(text)))
        .collect();
    let want = [
        (false, "1 Build"),
        (false, "built"),
        (false, "half"),
        (false, "Build passed in <time>."),
        (false, "Group 2, Ship"),
        (false, "2.1 Deploy"),
        (true, "deployed"),
        (true, "Deploy failed with exit code 3 after <time>."),
        (
            false,
            "Skipped 2.2 Build: it runs only if all earlier steps in this group passed.",
        ),
        (false, "3 Notify"),
        (false, "notified"),
        (false, "Notify passed in <time>."),
    ];
    assert_eq!(lines, want.map(|(stderr, text)| (stderr, text.to_string())));
    // The host shows the same, and who asked.
    let sandbox = pair.sandbox.state().me.name.clone();
    wait(&pair.host, "the host to show the run", |s| {
        s.command_runs
            .get(&release)
            .is_some_and(|r| r.status == RunStatus::Exited(Some(3)))
    });
    let shown = pair.host.state().command_runs[&release].clone();
    assert_eq!(shown.asked_by.as_deref(), Some(sandbox.as_str()));
    assert_eq!(shown.lines.len(), run.lines.len());

    // It still runs none of them by itself.
    pair.run(garden, build, &[]);
    let alone = pair.finished(build);
    let RunStatus::Failed(why) = &alone.status else {
        panic!("it ran: {alone:?}");
    };
    assert!(why.contains("doesn't run that command"), "{why}");
}

/// Each step gets the values and the files it was given, and nobody else's.
#[test]
fn values_and_files_reach_the_steps_they_were_sent_for() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let tag = command(&pair.host, garden, "Tag", "echo \"tag $INPUT_TAG\"");
    let text = CommandText::new("Notes", "echo \"notes $INPUT_TAG\"; cat \"$INPUT_NOTES\"");
    let notes = command_with(
        &pair.host,
        garden,
        text.typed(vec![
            typed("INPUT_TAG", "name"),
            typed("INPUT_NOTES", "file"),
        ]),
    );
    let steps = chain([
        step(tag),
        group("", [again(Until::Count, 2, 0, step(notes))]),
    ]);
    let release = pair.offered_chain(garden, "Release", steps);
    let file = ds.path().join("notes.md");
    std::fs::write(&file, "# Fixes\n").unwrap();
    let send = |tag: &str| {
        pair.run_with_files(
            garden,
            release,
            &[
                ("1.INPUT_TAG", "v1"),
                ("2.1.INPUT_TAG", tag),
                ("2.1.INPUT_NOTES", ""),
            ],
            vec![("2.1.INPUT_NOTES".into(), vec![file.clone()])],
        );
        pair.finished(release)
    };
    // A value that a later step can't take stops the run before the first.
    let refused = send("v 2");
    let RunStatus::Failed(why) = &refused.status else {
        panic!("it ran: {refused:?}");
    };
    assert!(
        why.contains("`Release` did not run. Step 2.1, `Notes`: Tag must be"),
        "{why}"
    );
    assert_eq!(printed(&refused), []);
    assert!(!pair.host.state().command_runs.contains_key(&release));

    let run = send("v2");
    assert_eq!(run.status, RunStatus::Exited(Some(0)), "{run:?}");
    // The second time it runs, the step has its file again.
    let said = printed(&run).into_iter().map(|(_, line)| line);
    let said = said.filter(|l| ["tag", "notes", "#"].iter().any(|w| l.starts_with(w)));
    assert_eq!(
        said.collect::<Vec<_>>(),
        ["tag v1", "notes v2", "# Fixes", "notes v2", "# Fixes"]
    );
    // They are gone from the host with the run.
    let kept = dh.path().join("home").join("run-files");
    assert!(kept.exists());
    wait(&pair.host, "the files to go", |_| {
        std::fs::read_dir(&kept).map_or(true, |d| d.count() == 0)
    });
}

#[test]
fn the_asker_hears_which_step_runs_and_which_try_it_is() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let third = here(
        "echo x >> runs; test $(wc -l < runs) -ge 3",
        "Add-Content runs x; if (@(Get-Content runs).Count -lt 3) { exit 1 }",
    );
    let check = command(&pair.host, garden, "Check", third);
    let ready = again(Until::Passes, 10, 1, step(check));
    let poll = pair.offered_chain(garden, "Poll", chain([ready]));
    pair.run(garden, poll, &[]);
    let key = (pair.host_id, garden, poll);
    wait(&pair.sandbox, "the second try", |s| {
        let at = s.remote_runs.get(&key).and_then(|r| r.at.as_deref());
        at == Some("Running 1 Check · try 2 of at most 10")
            || at == Some("Waiting 1 second to run 1 Check again")
    });
    let run = pair.finished(poll);
    assert_eq!(run.status, RunStatus::Exited(Some(0)));
    let tries: Vec<&str> = printed(&run)
        .into_iter()
        .map(|(_, l)| l)
        .filter(|l| l.contains("try"))
        .collect();
    assert_eq!(
        tries,
        [
            "1 Check · try 1 of at most 10",
            "1 Check · try 2 of at most 10",
            "1 Check · try 3 of at most 10"
        ]
    );
}
