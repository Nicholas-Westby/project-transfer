use super::super::check::tests::{DESK, KEPT, LAPTOP, TOKEN, site};
use super::super::{NewChain, NewCommand, Shown as Sheet, shown};
use super::*;
use crate::chain::testing::{chain, group, step};
use crate::chain::{When, allow};
use uuid::Uuid;

const LINT: Uuid = Uuid::from_u128(14);

fn waiting(what: What) -> Item {
    Item {
        options: Default::default(),
        project: site().id,
        note: String::new(),
        reason: String::new(),
        what,
        rejection_reason: String::new(),
        state: State::Waiting,
        problem: None,
    }
}

/// A new `Lint`, and a chain that runs it, then `API token`, which the
/// laptop may run, and `Deploy`, which only the desk may.
fn proposal() -> Received {
    let lint = What::New(NewCommand {
        label: "Lint".into(),
        line: "make lint".into(),
        description: String::new(),
        types: Vec::new(),
    });
    let steps = chain([
        step(Runs::Item(0)).on(When::Always),
        group(
            "Ship",
            [
                step(Runs::Command(TOKEN)).on(When::Always),
                step(Runs::Command(KEPT)),
            ],
        ),
    ]);
    let release = What::NewChain(NewChain {
        label: "Release".into(),
        description: String::new(),
        steps,
    });
    Received {
        id: Uuid::from_u128(5),
        from: LAPTOP,
        from_name: "Laptop".into(),
        at_ms: 0,
        items: vec![waiting(lint), waiting(release)],
        reply: String::new(),
        done_at_ms: None,
    }
}

fn sheet(r: &Received, p: &Project) -> Sheet {
    shown(r, 1, std::slice::from_ref(p), &[]).unwrap()
}

fn lines(s: &Sheet) -> Vec<(String, String)> {
    let steps = s.chain.as_ref().unwrap().after.numbered().into_iter();
    steps
        .map(|(_, s)| (s.command.label.clone(), s.command.line.clone()))
        .collect()
}

/// `Lint` as accepting the first item saves it.
fn accepted(r: &mut Received, p: &mut Project) {
    let mut lint = p.commands[1].clone();
    (lint.id, lint.label, lint.line) = (LINT, "Lint".into(), "make lint".into());
    crate::remote_commands::allow(&mut lint, &[LAPTOP], 30);
    p.commands.push(lint);
    r.items[0].state = State::Accepted { command: LINT };
}

#[test]
fn every_step_shows_its_text_and_the_chain_what_else_it_lets_run() {
    let s = sheet(&proposal(), &site());
    assert_eq!(
        lines(&s),
        [
            ("Lint".into(), "make lint".into()),
            ("API token".into(), "./token.sh \"$INPUT_ENV\"".into()),
            ("Deploy".into(), "./deploy.sh".into()),
        ]
    );
    let shown = s.chain.as_ref().unwrap();
    assert_eq!(
        shown.lets,
        [Lets {
            computer: LAPTOP,
            names: vec!["Deploy".into()]
        }]
    );
    assert_eq!(shown.first, ["Lint"]);
    assert_eq!(s.unacceptable(), None);
}

#[test]
fn a_chain_names_every_new_command_it_waits_for() {
    let mut r = proposal();
    let What::New(mut build) = r.items[0].what.clone() else {
        unreachable!()
    };
    build.label = "Build".into();
    let steps = chain([
        step(Runs::Item(0)).on(When::Always),
        step(Runs::Item(1)).on(When::Always),
        step(Runs::Item(0)),
    ]);
    let What::NewChain(all) = &mut r.items[1].what else {
        unreachable!()
    };
    all.steps = steps;
    r.items.insert(1, waiting(What::New(build)));
    let s = shown(&r, 2, &[site()], &[]).unwrap();
    assert_eq!(
        s.chain.unwrap().waits().as_deref(),
        Some("This chain runs `Lint` and `Build`. Accept those first, or accept all together.")
    );
}

/// Accept all sends what the sheet showed of every item at once: once the
/// command is there, the chain that runs it is still what was shown.
#[test]
fn accepting_the_command_a_chain_needs_changes_nothing_of_what_it_showed() {
    let (mut r, mut p) = (proposal(), site());
    let before = sheet(&r, &p);
    accepted(&mut r, &mut p);
    let after = sheet(&r, &p);
    assert_eq!(after.hash, before.hash);
    assert_eq!(after.chain.unwrap().waits(), None);
    let What::NewChain(n) = &r.items[1].what else {
        unreachable!()
    };
    let saved = placed(p.id, &n.steps, &r.items).unwrap();
    let wanted = [LINT, TOKEN, KEPT].map(crate::chain::CommandRef::from);
    assert_eq!(saved.commands(), wanted);
}

#[test]
fn a_chain_without_a_command_it_runs_can_not_be_accepted() {
    let mut r = proposal();
    r.items[0].state = State::Rejected;
    let why = sheet(&r, &site()).unacceptable().unwrap();
    assert_eq!(
        why,
        "Step 1 runs `Lint`, which you rejected, so the chain can't be accepted. Reject it too."
    );
    let mut p = site();
    p.commands[1].deleted = true;
    let why = sheet(&proposal(), &p).unacceptable().unwrap();
    assert_eq!(
        why,
        "The command of step 2.2 is gone from this project, so the chain can't be accepted. \
         Reject it."
    );
    let What::NewChain(n) = &proposal().items[1].what else {
        unreachable!()
    };
    assert!(placed(p.id, &n.steps, &r.items).is_err());
}

/// What was accepted is what the sheet showed, or it waits to be looked
/// over again.
#[test]
fn anything_that_changes_what_accepting_does_changes_the_hash() {
    let then = sheet(&proposal(), &site()).hash;
    type Changes = [(&'static str, fn(&mut Project)); 4];
    let changes: Changes = [
        ("a text", |p| p.commands[1].line = "rm -rf build".into()),
        ("a name", |p| p.commands[1].label = "Deploy all".into()),
        ("what an input takes", |p| p.commands[0].input_types.clear()),
        // Then the chain lets the laptop run one command less, or more.
        ("who may run one alone", |p| {
            crate::remote_commands::allow(&mut p.commands[1], &[DESK, LAPTOP], 30);
        }),
    ];
    for (what, change) in changes {
        let mut p = site();
        change(&mut p);
        assert_ne!(sheet(&proposal(), &p).hash, then, "{what}");
    }
    let mut moved = site();
    moved.folders[0].local_path = Some("elsewhere".into());
    assert_ne!(sheet(&proposal(), &moved).hash, then, "working folder");
    let mut r = proposal();
    let What::NewChain(n) = &mut r.items[1].what else {
        unreachable!()
    };
    *n.steps.steps[1].when_mut() = When::Always;
    assert_ne!(sheet(&r, &site()).hash, then, "a condition");
}

#[test]
fn a_command_decision_covers_the_chains_affected_and_who_runs_them() {
    use super::super::Change;
    use crate::chain::testing::saved;
    let edit = What::Change(Change {
        command: TOKEN,
        line: Some("echo updated".into()),
        label: None,
        description: None,
        types: Vec::new(),
    });
    let delete = What::Delete {
        command: TOKEN,
        label: "API token".into(),
    };
    for what in [edit, delete] {
        let mut p = site();
        let mut r = proposal();
        r.items[1] = waiting(what);
        let before = sheet(&r, &p).hash;
        let mut c = saved(29, "Release", chain([step(TOKEN)]));
        let texts = c.chain.as_ref().unwrap().texts(&[], &p);
        allow(&mut c, vec![DESK], texts);
        p.commands.push(c);
        let now = sheet(&r, &p).hash;
        assert_ne!(now, before);
        p.commands
            .last_mut()
            .unwrap()
            .remote
            .as_mut()
            .unwrap()
            .computers
            .push(LAPTOP);
        assert_ne!(sheet(&r, &p).hash, now);
    }
}

#[test]
fn a_change_shows_the_steps_as_they_are_and_everyone_it_lets_run_more() {
    let mut p = site();
    let mut c = p.commands[1].clone();
    (c.id, c.label, c.line) = (LINT, "Release".into(), String::new());
    c.chain = Some(chain([step(TOKEN).on(When::Always)]));
    c.minimum_s = std::num::NonZeroU32::new(300);
    let texts = c.chain.as_ref().unwrap().texts(&[], &p);
    allow(&mut c, vec![LAPTOP, DESK], texts);
    p.commands.push(c);
    let mut r = proposal();
    let steps = chain([step(Runs::Command(TOKEN)), step(Runs::Command(KEPT))]);
    r.items[1] = waiting(What::ChangeChain(super::super::ChainChange {
        command: LINT,
        label: None,
        description: None,
        steps: Some(steps.tidied()),
    }));
    let s = sheet(&r, &p);
    assert_eq!(s.after.minimum_s, std::num::NonZeroU32::new(300));
    let draft = crate::proposals::Revision::new(&s, &Default::default(), false);
    p.commands[2].minimum_s = None;
    let changed = sheet(&r, &p);
    assert!(draft.check(&r.items[1].what, &changed, &[]).is_err());
    let shown = s.chain.unwrap();
    let before = shown.before.unwrap();
    assert_eq!(before.numbered().len(), 1);
    assert_eq!(shown.after.numbered().len(), 2);
    let names = |n: usize| shown.lets[n].names.clone();
    // The chain ran `API token` for the desk before the change too.
    assert_eq!((names(0), names(1)), (vec!["Deploy".into()], Vec::new()));
    // Gone, there is nothing to show.
    p.commands[2].deleted = true;
    assert_eq!(super::super::shown(&r, 1, &[p], &[]), None);
}
