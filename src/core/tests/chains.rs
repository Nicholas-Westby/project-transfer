use super::*;
use crate::chain::{Args, Chain, Group, Step, When};
use crate::command_text::CommandText;
use crate::model::{Command, Project};

fn setup(lines: &[&str]) -> (Fixture, Project) {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    for (i, line) in lines.iter().enumerate() {
        f.act(Action::AddCommand(
            p.id,
            CommandText::new(format!("Task {i}"), *line),
        ));
    }
    let p = f.project();
    (f, p)
}

fn group(p: &Project, when: When, steps: &[(usize, When)]) -> Group {
    Group {
        name: "Stage".into(),
        when,
        steps: steps
            .iter()
            .map(|(i, w)| Step {
                command: p.commands[*i].id,
                when: *w,
            })
            .collect(),
    }
}

fn save(f: &Fixture, p: &Project, groups: Vec<Group>) -> Command {
    f.act(Action::SaveChain(
        p.id,
        None,
        "Test chain".into(),
        Chain { groups },
    ));
    let saved = f.store().load_projects().unwrap();
    let c = saved[0].commands.last().unwrap().clone();
    assert!(c.chain.is_some());
    c
}

fn run(p: &Project, c: &Command, args: Vec<Args>) -> Action {
    let hash = c.chain.as_ref().unwrap().review(p).unwrap();
    Action::RunChain(p.id, c.id, hash, args)
}

fn done(f: &Fixture, id: crate::model::CommandId) -> RunStatus {
    wait_until(&f.core, "chain to finish", |s| {
        s.command_runs
            .get(&id)
            .is_some_and(|r| r.status != RunStatus::Running)
    });
    f.core.state().command_runs[&id].status.clone()
}

#[cfg(unix)]
#[test]
fn conditions_follow_executed_steps_and_every_group_remembers_failures() {
    use When::*;
    let (f, p) = setup(&[
        "echo a >> trace",
        "echo b >> trace; exit 3",
        "echo wrong >> trace",
        "echo $INPUT_NOTE >> trace",
        "echo finish >> trace",
    ]);
    let c = save(
        &f,
        &p,
        vec![
            group(
                &p,
                Always,
                &[
                    (0, Always),
                    (1, Success),
                    (2, Success),
                    (3, Failure),
                    (4, Always),
                ],
            ),
            group(&p, Success, &[(2, Always)]),
            group(&p, Failure, &[(3, Always)]),
        ],
    );
    let mut args = vec![Args::default(); 7];
    for (at, note) in [(3, "handled"), (6, "recovered")] {
        args[at].values = vec![("INPUT_NOTE".into(), note.into())];
    }
    f.act(run(&p, &c, args));
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(3)));
    assert_eq!(
        std::fs::read_to_string(f.folder("app").join("trace")).unwrap(),
        "a\nb\nhandled\nfinish\nrecovered\n"
    );
    let s = f.core.state();
    assert!(
        s.command_runs[&c.id]
            .lines
            .iter()
            .any(|l| l.text.contains("Skipped group 2"))
    );
}

#[cfg(unix)]
#[test]
fn stopping_a_chain_stops_the_active_step_and_skips_even_always() {
    let (f, p) = setup(&["echo ready; sleep 30", "touch wrong"]);
    let c = save(
        &f,
        &p,
        vec![group(
            &p,
            When::Always,
            &[(0, When::Always), (1, When::Always)],
        )],
    );
    f.act(run(&p, &c, vec![Args::default(); 2]));
    wait_until(&f.core, "first step", |s| {
        s.command_runs[&c.id]
            .lines
            .iter()
            .any(|l| l.text == "ready")
    });
    f.act(Action::StopCommand(c.id));
    assert_eq!(done(&f, c.id), RunStatus::Exited(None));
    assert!(!f.folder("app").join("wrong").exists());
}

#[test]
fn an_edited_or_missing_step_cannot_run_an_old_review() {
    let (f, p) = setup(&["echo old"]);
    let c = save(&f, &p, vec![group(&p, When::Always, &[(0, When::Always)])]);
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
    assert!(c.chain.unwrap().check(&f.project()).is_err());
}

#[test]
fn chains_stay_local_and_cannot_contain_chains_or_builtins() {
    let (f, p) = setup(&["echo hello"]);
    let c = save(&f, &p, vec![group(&p, When::Always, &[(0, When::Always)])]);
    let mut p = f.project();
    let wire = crate::remote_commands::as_sent(&c);
    assert!(wire.deleted && wire.chain.is_none() && wire.label.is_empty());
    assert!(crate::remote_commands::from_peer(&c).chain.is_none());
    p.commands.push(crate::remote_commands::push_files(&[], 1));
    for i in [1, 2] {
        let chain = Chain {
            groups: vec![group(&p, When::Always, &[(i, When::Always)])],
        };
        assert!(chain.check(&p).is_err());
    }
    f.act(Action::SaveChain(
        p.id,
        Some(c.id),
        "Renamed".into(),
        c.chain.unwrap(),
    ));
    assert_eq!(f.project().commands[1].label, "Renamed");
    f.act(Action::DeleteCommand(p.id, c.id));
    assert!(!f.project().commands[0].deleted);
}

#[cfg(unix)]
#[test]
fn a_failed_start_allows_recovery_without_erasing_earlier_failures() {
    use When::*;
    let (f, p) = setup(&[
        "echo $INPUT_MISSING > wrong",
        "echo notified >> trace",
        "echo recovered >> trace",
        "echo wrong >> trace",
        "echo cleanup >> trace",
    ]);
    let c = save(
        &f,
        &p,
        vec![
            group(
                &p,
                Always,
                &[
                    (0, Always),
                    (1, Failure),
                    (2, Success),
                    (3, AllPassed),
                    (4, AnyFailed),
                ],
            ),
            group(&p, Failure, &[(2, Always)]),
            group(&p, AllPassed, &[(3, Always)]),
            group(&p, AnyFailed, &[(4, Always)]),
        ],
    );
    f.act(run(&p, &c, vec![Args::default(); 8]));
    assert!(matches!(done(&f, c.id), RunStatus::Failed(_)));
    assert_eq!(
        std::fs::read_to_string(f.folder("app").join("trace")).unwrap(),
        "notified\nrecovered\ncleanup\nrecovered\ncleanup\n"
    );
    assert!(!f.folder("app").join("wrong").exists());
}

#[test]
fn repeated_steps_keep_file_inputs_and_output_separate() {
    use crate::input_types::{InputType, TypedInput};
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
    let c = save(
        &f,
        &p,
        vec![group(
            &p,
            When::Always,
            &[(0, When::Always), (0, When::AllPassed)],
        )],
    );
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
    assert_eq!(output, ["first", "second"]);
}
