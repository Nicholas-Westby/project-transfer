//! What a chain's steps are, and what becomes of a run when they change.

use super::chains::{did, done, edit_of, run, save, setup};
use super::*;
use crate::chain::testing::{chain, group, step};
use crate::chain::{Args, Until, When};
use crate::command_text::CommandText;
use crate::input_types::{InputType, TypedInput};

#[test]
fn an_edited_or_missing_step_cannot_run_an_old_review() {
    let (f, p) = setup(&["echo old"]);
    let c = save(&f, &p, chain([group("", [step(p.commands[0].id)])]));
    let before = run(&p, &c, vec![Args::default()]);
    let child = p.commands[0].id;
    f.act(Action::EditCommand(
        p.id,
        child,
        CommandText::new("updated", "echo changed"),
    ));
    f.act(before);
    assert!(f.last_activity().text.contains("changed"));
    assert!(!f.core.state().command_runs.contains_key(&c.id));
    f.act(Action::DeleteCommand(p.id, child));
    assert!(c.chain.unwrap().check(&[], &f.project()).is_err());
}

/// What was looked over is what runs, down to the last of the times a step
/// repeats: a chain whose command changes meanwhile goes no further.
#[test]
fn a_command_edited_while_the_chain_runs_does_not_run_again() {
    let (f, p) = setup(&["echo '> one'; exit 1"]);
    let mut again = step(p.commands[0].id).times(Until::Passes, 1_000);
    again.repeat_mut().as_mut().unwrap().wait_s = 1;
    let c = save(&f, &p, chain([again]));
    f.act(run(&p, &c, vec![Args::default()]));
    wait_until(&f.core, "the first try", |s| {
        let at = s.command_runs[&c.id].at.as_deref();
        at.is_some_and(|at| at.starts_with("Waiting"))
    });
    f.act(Action::EditCommand(
        p.id,
        p.commands[0].id,
        CommandText::new("Task 0", "echo '> two'"),
    ));
    let RunStatus::Failed(why) = done(&f, c.id) else {
        panic!("{:?}", f.core.state().command_runs[&c.id]);
    };
    assert!(why.contains("changed while it ran"), "{why}");
    let ran = did(&f, c.id);
    assert!(ran.starts_with("one") && !ran.contains("two"), "{ran}");
}

#[test]
fn changing_a_later_step_blocks_the_next_retry_too() {
    let (f, p) = setup(&["echo '> first'", "echo '> last'"]);
    let mut again = step(p.commands[0].id).times(Until::Count, 2);
    again.repeat_mut().as_mut().unwrap().wait_s = 1;
    let c = save(&f, &p, chain([again, step(p.commands[1].id)]));
    f.act(run(&p, &c, vec![Args::default(); 2]));
    wait_until(&f.core, "the wait", |s| {
        s.command_runs[&c.id]
            .at
            .as_deref()
            .is_some_and(|at| at.starts_with("Waiting"))
    });
    f.act(Action::EditCommand(
        p.id,
        p.commands[1].id,
        CommandText::new("Task 1", "echo '> changed'"),
    ));
    assert!(matches!(done(&f, c.id), RunStatus::Failed(_)));
    assert_eq!(did(&f, c.id), "first");
}

#[test]
fn a_chain_never_travels_and_holds_no_chain_or_built_in_command() {
    let (f, p) = setup(&["echo hello"]);
    let c = save(&f, &p, chain([step(p.commands[0].id)]));
    let mut p = f.project();
    let wire = crate::remote_commands::as_sent(&c);
    assert!(wire.deleted && wire.chain.is_none() && wire.label.is_empty());
    assert!(crate::remote_commands::from_peer(&c).chain.is_none());
    p.commands.push(crate::remote_commands::push_files(&[], 1));
    for n in [1, 2] {
        assert!(chain([step(p.commands[n].id)]).check(&[], &p).is_err());
    }
    let mut renamed = edit_of(&p, Some(c.id), c.chain.unwrap());
    renamed.name = "Renamed".into();
    f.act(Action::SaveChain(renamed.into()));
    assert_eq!(f.project().commands[1].label, "Renamed");
    // Its commands stay when it goes.
    f.act(Action::DeleteCommand(p.id, c.id));
    assert!(!f.project().commands[0].deleted);
}

/// A chain is edited as a chain, and a command as a command.
#[test]
fn a_chain_is_not_given_a_text_nor_a_command_steps() {
    let (f, p) = setup(&["echo hello"]);
    let c = save(&f, &p, chain([step(p.commands[0].id)]));
    f.act(Action::EditCommand(
        p.id,
        c.id,
        CommandText::new("Build", "make"),
    ));
    assert!(f.last_activity().text.contains("is a chain"));
    assert_eq!(f.project().commands[1].line, "");
    let p = f.project();
    let steps = chain([step(p.commands[0].id)]);
    f.act(Action::SaveChain(
        edit_of(&p, Some(p.commands[0].id), steps).into(),
    ));
    assert_eq!(f.last_activity().text, "This command is no longer a chain.");
    assert_eq!(f.project().commands[0].chain, None);
}

#[test]
fn a_failed_start_allows_recovery_without_erasing_earlier_failures() {
    use When::*;
    let (f, p) = setup(&[
        "echo \"> wrong $INPUT_MISSING\"",
        "echo '> notified'",
        "echo '> recovered'",
        "echo '> wrong'",
        "echo '> cleanup'",
    ]);
    let id = |n: usize| p.commands[n].id;
    let steps = chain([
        group(
            "Stage",
            [
                step(id(0)),
                step(id(1)).on(Failure),
                step(id(2)).on(Success),
                step(id(3)).on(AllPassed),
                step(id(4)).on(AnyFailed),
            ],
        ),
        step(id(2)).on(Failure),
        step(id(3)).on(AllPassed),
        step(id(4)).on(AnyFailed),
    ]);
    let c = save(&f, &p, steps);
    f.act(run(&p, &c, vec![Args::default(); 8]));
    assert!(matches!(done(&f, c.id), RunStatus::Failed(_)));
    assert_eq!(
        did(&f, c.id),
        "notified recovered cleanup recovered cleanup"
    );
}

#[test]
fn each_step_gets_its_own_files_each_time_it_runs() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let line = if cfg!(windows) {
        r#"Get-Content -LiteralPath "$INPUT_DOC""#
    } else {
        r#"cat "$INPUT_DOC""#
    };
    let text = CommandText::new("Print", line).typed(vec![TypedInput {
        var: "INPUT_DOC".into(),
        kind: InputType::builtin("file"),
    }]);
    f.act(Action::AddCommand(p.id, text));
    let p = f.project();
    let print = p.commands[0].id;
    let steps = chain([step(print).times(Until::Count, 2), step(print)]);
    let c = save(&f, &p, steps);
    let args = ["first", "second"]
        .into_iter()
        .map(|name| {
            let path = f.dir.path().join(name);
            std::fs::write(&path, format!("{name}\n")).unwrap();
            Args {
                files: vec![("INPUT_DOC".into(), vec![path])],
                ..Default::default()
            }
        })
        .collect();
    f.act(run(&p, &c, args));
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(0)));
    let state = f.core.state();
    let output: Vec<_> = state.command_runs[&c.id]
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .filter(|l| matches!(*l, "first" | "second"))
        .collect();
    assert_eq!(output, ["first", "first", "second"]);
}
