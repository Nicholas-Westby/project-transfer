//! What the sheet shows of a proposed chain with steps of another project,
//! and that accepting is held to all of it.

use super::super::chains::projects_run_in;
use super::super::chains::testing::{PUBLISH, TOOLS, there, tools};
use super::super::check::tests::{KEPT, LAPTOP, SITE, site};
use super::super::{NewChain, NewCommand, Shown as Sheet, shown};
use super::*;
use crate::chain::When;
use crate::chain::testing::{chain, step};
use crate::remote_commands::allow;
use uuid::Uuid;

const LINT: Uuid = Uuid::from_u128(34);

fn waiting(project: ProjectId, what: What) -> Item {
    Item {
        options: Default::default(),
        project,
        note: String::new(),
        reason: String::new(),
        what,
        rejection_reason: String::new(),
        state: State::Waiting,
        problem: None,
    }
}

/// A new `Lint` for the project `of`, and a chain of `Site` that runs it,
/// then `Publish` of `tools`, which only the desk may run, and `Deploy`,
/// as is that.
fn proposal(of: ProjectId, options: Options) -> Received {
    let lint = What::New(NewCommand {
        label: "Lint".into(),
        line: "make lint".into(),
        description: String::new(),
        types: Vec::new(),
    });
    let mut lint = waiting(of, lint);
    lint.options = options;
    let release = What::NewChain(NewChain {
        label: "Release".into(),
        description: String::new(),
        steps: chain([
            step(Runs::Item(0)).on(When::Always),
            step(there(PUBLISH)),
            step(Runs::Command(KEPT)),
        ]),
    });
    Received {
        id: Uuid::from_u128(5),
        from: LAPTOP,
        from_name: "Laptop".into(),
        at_ms: 0,
        items: vec![lint, waiting(SITE, release)],
        reply: String::new(),
        done_at_ms: None,
    }
}

fn sheet(r: &Received, all: &[Project]) -> Sheet {
    shown(r, 1, all, &[]).unwrap()
}

/// `Lint` as accepting the first item saves it.
fn accept(r: &mut Received, all: &mut [Project]) {
    let item = &r.items[0];
    let p = all.iter_mut().find(|p| p.id == item.project).unwrap();
    let mut lint = p.commands[1].clone();
    (lint.id, lint.label, lint.line) = (LINT, "Lint".into(), "make lint".into());
    lint.minimum_s = item.options.every_s;
    let computers: &[InstanceId] = match item.options.no_direct {
        true => &[],
        false => &[LAPTOP],
    };
    allow(&mut lint, computers, 30);
    p.commands.push(lint);
    r.items[0].state = State::Accepted { command: LINT };
}

#[test]
fn each_step_of_another_project_names_it_and_shows_its_folder() {
    let r = proposal(TOOLS, Options::default());
    let s = sheet(&r, &[site(), tools()]);
    let chain = s.chain.as_ref().unwrap();
    let steps = chain.after.numbered().into_iter();
    let steps: Vec<_> = steps
        .map(|(_, s)| (s.command.title(), s.command.folder.clone()))
        .collect();
    let folder = tools().folders[0].local_path.clone();
    assert!(folder.is_some());
    assert_eq!(
        steps,
        [
            ("Lint · tools".into(), folder.clone()),
            ("Publish · tools".into(), folder),
            ("Deploy".into(), None),
        ]
    );
    assert_eq!(chain.first, ["Lint · tools"]);
    assert_eq!(chain.lets[0].names, ["Publish · tools", "Deploy"]);
    assert_eq!(s.unacceptable(), None);
    let projects = projects_run_in(&r, &r.items[1], &[site(), tools()]);
    assert_eq!(projects, [SITE, TOOLS]);
    let lint = projects_run_in(&r, &r.items[0], &[site(), tools()]);
    assert_eq!(lint, [TOOLS]);
}

/// Accept all sends the hash of what each showed at once. The chain has to
/// be the same once the command is there: also where that doesn't run for
/// the laptop by itself, or not as often as it likes.
#[test]
fn a_new_command_changes_nothing_of_what_the_chain_showed_once_it_is_accepted() {
    let limited = Options {
        every_s: NonZeroU32::new(60),
        ..Options::default()
    };
    let in_chains_only = Options {
        no_direct: true,
        ..Options::default()
    };
    for of in [SITE, TOOLS] {
        for options in [&Options::default(), &limited, &in_chains_only] {
            let mut all = [site(), tools()];
            let mut r = proposal(of, options.clone());
            let before = sheet(&r, &all);
            accept(&mut r, &mut all);
            let after = sheet(&r, &all);
            assert_eq!(after.hash, before.hash, "{of} {options:?}");
            let (before, after) = (before.chain.unwrap(), after.chain.unwrap());
            assert_eq!(after.lets, before.lets);
            assert_eq!(after.limits, before.limits);
            assert_eq!(after.limits[0], options.every_s);
            let named = after.lets[0].names[0].starts_with("Lint");
            assert_eq!(named, options.no_direct, "the chain lets it run that");
            assert_eq!(after.waits(), None);
            let What::NewChain(n) = &r.items[1].what else {
                unreachable!()
            };
            let saved = placed(SITE, &n.steps, &r.items).unwrap();
            assert_eq!(saved.commands()[0], CommandRef::new(of, LINT, SITE));
        }
    }
}

/// Before the new command is there and after.
#[test]
fn anything_the_sheet_says_of_the_other_project_is_in_the_hash() {
    type Changes = [(&'static str, fn(&mut Project)); 7];
    let changes: Changes = [
        ("its name", |p| p.name = "shared-tools".into()),
        ("its folder", |p| {
            p.folders[0].local_path = Some("elsewhere".into());
        }),
        ("no folder", |p| p.folders[0].local_path = None),
        ("a text", |p| p.commands[1].line = "rm -rf build".into()),
        ("a command's name", |p| p.commands[1].label = "Ship".into()),
        ("who may run one alone", |p| {
            allow(&mut p.commands[1], &[LAPTOP], 30);
        }),
        ("a rate limit", |p| {
            p.commands[1].minimum_s = NonZeroU32::new(60);
        }),
    ];
    for accepted in [false, true] {
        let mut all = [site(), tools()];
        let mut r = proposal(TOOLS, Options::default());
        if accepted {
            accept(&mut r, &mut all);
        }
        let then = sheet(&r, &all).hash;
        for (what, change) in &changes {
            let mut all = all.clone();
            change(&mut all[1]);
            assert_ne!(sheet(&r, &all).hash, then, "{what}");
        }
    }
}

/// The folder of a new command is said with the chain also where nothing
/// else of that project is a step.
#[test]
fn where_only_a_new_command_is_of_the_other_project_its_folder_counts_too() {
    let mut r = proposal(TOOLS, Options::default());
    let What::NewChain(n) = &mut r.items[1].what else {
        unreachable!()
    };
    n.steps = chain([step(Runs::Item(0))]);
    let then = sheet(&r, &[site(), tools()]).hash;
    let mut moved = tools();
    moved.folders[0].local_path = Some("elsewhere".into());
    assert_ne!(sheet(&r, &[site(), moved]).hash, then);
    let mut named = tools();
    named.name = "shared-tools".into();
    assert_ne!(sheet(&r, &[site(), named]).hash, then);
}

#[test]
fn a_chain_can_not_be_accepted_once_the_other_project_is_gone() {
    let r = proposal(TOOLS, Options::default());
    let why = |all: &[Project]| sheet(&r, all).unacceptable().unwrap();
    assert_eq!(
        why(&[site()]),
        "The project of step 1 is no longer on this computer, so the chain can't be accepted. \
         Reject it."
    );
    let mut all = [site(), tools()];
    all[1].commands[1].deleted = true;
    assert_eq!(
        why(&all),
        "The command of step 2 is gone from the project tools, so the chain can't be accepted. \
         Reject it."
    );
    let What::NewChain(n) = &r.items[1].what else {
        unreachable!()
    };
    assert!(placed(SITE, &n.steps, &r.items).is_err());
}
