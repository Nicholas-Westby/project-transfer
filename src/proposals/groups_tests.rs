//! Which commands a groups item finds, and what its proposer hears where
//! it finds none: any of a project that computer has too, and elsewhere
//! only the ones it may run.

use super::*;
use crate::model::ProjectId;
use crate::model::groups::Group;
use crate::proposals::check::tests::{DESK, KEPT, LAPTOP, SITE, TOKEN, settings, site};
use crate::proposals::layout::{Layouts, layouts};
use crate::proposals::{Here, ItemProblem, Proposed, ProposedItem, take_in};
use crate::protocol::Response;
use crate::remote_commands;

type Taken = Result<Vec<Item>, Vec<ItemProblem>>;

/// Laptop, which has the projects in `both` too, asks for `command` to go
/// to a new group.
fn moved(p: &Project, command: &str, both: &[ProjectId]) -> Taken {
    let create = Change::Create {
        group: "Release".into(),
    };
    asked(p, vec![create, to(command, "Release")], both, None)
}

fn to(command: &str, group: &str) -> Change {
    Change::Move {
        command: command.into(),
        computer: None,
        group: group.into(),
        position: None,
    }
}

fn asked(
    p: &Project,
    edits: Vec<Change>,
    both: &[ProjectId],
    order: Option<CommandOrder>,
) -> Taken {
    let item = ProposedItem {
        options: Default::default(),
        project: SITE,
        note: String::new(),
        reason: "So releases are together.".into(),
        what: Proposed::Groups(edits),
    };
    let here = Here {
        orders: &order.map(|o| (SITE, o)).into_iter().collect(),
        projects: std::slice::from_ref(p),
        custom: &[],
        from: LAPTOP,
        who: "Laptop",
        me: "Desktop",
        both,
    };
    take_in(&[item], &here)
}

fn targets(items: Vec<Item>) -> Vec<Runs> {
    let What::Groups(plan) = &items[0].what else {
        panic!("not groups")
    };
    plan.targets.clone()
}

fn why(result: Result<Vec<Item>, Vec<ItemProblem>>) -> String {
    let problems = result.expect_err("taken in");
    assert_eq!(problems.len(), 1);
    problems[0].problem.clone()
}

/// Only Desk may run Deploy. Its name and id are on the list Laptop gets.
#[test]
fn a_computer_that_has_the_project_too_moves_any_command_there() {
    let p = site();
    assert!(!remote_commands::allowed(&[], &p, &p.commands[1], LAPTOP));
    for command in ["Deploy", "deploy", &KEPT.to_string()] {
        let items = moved(&p, command, &[SITE]).unwrap();
        assert_eq!(targets(items), [Runs::Command(KEPT)], "{command}");
    }
    let said = why(moved(&p, "Release notes", &[SITE]));
    assert!(
        said.contains("Desktop has no “Release notes” in “Site”") && said.contains("/v1/groups"),
        "{said}"
    );
}

/// Else names could be tried one by one until one is there.
#[test]
fn elsewhere_a_command_it_may_not_run_reads_as_one_that_is_not_there() {
    let p = site();
    for both in [&[][..], &[DESK]] {
        let items = moved(&p, "API token", both).unwrap();
        assert_eq!(targets(items), [Runs::Command(TOKEN)]);
        let there = why(moved(&p, "Deploy", both));
        assert_eq!(there, why(moved(&p, "Release notes", both)));
        assert_eq!(there, why(moved(&p, &KEPT.to_string(), both)));
        assert!(!there.contains("Deploy"), "{there}");
    }
}

#[test]
fn a_name_that_two_commands_have_asks_for_the_id() {
    let mut p = site();
    p.commands[1].label = "API token".into();
    let said = why(moved(&p, "API token", &[SITE]));
    assert!(
        said.contains("more than one") && said.contains("id"),
        "{said}"
    );
    let items = moved(&p, &KEPT.to_string(), &[SITE]).unwrap();
    assert_eq!(targets(items), [Runs::Command(KEPT)]);
}

/// Who may run a command says nothing of where its row goes: only one that
/// is gone can't be moved any more.
#[test]
fn a_move_is_fit_for_as_long_as_its_command_is_there() {
    let mut p = site();
    let Ok(items) = moved(&p, "API token", &[SITE]) else {
        panic!("turned away")
    };
    let What::Groups(plan) = &items[0].what else {
        panic!("not groups")
    };
    let review = |p: &Project| plan.preview(p, LAPTOP, &[], None).map_err(Unfit::for_user);
    p.commands[0].remote = None;
    let lines = review(&p).unwrap_or_else(|why| panic!("{why}")).lines;
    assert_eq!(
        lines[1],
        "Move “API token” from “Ungrouped” to “Release” at the end"
    );
    p.commands[0].deleted = true;
    let Err(why) = review(&p) else {
        panic!("the command is gone")
    };
    let gone = "is gone from this project. Reject the group changes.";
    assert!(why.ends_with(gone) && why.starts_with('“'), "{why}");
}

/// Whichever edit fails, and for whatever reason: else one could try name
/// after name until an answer differs.
#[test]
fn elsewhere_a_group_that_is_there_reads_as_one_that_is_not() {
    let p = site();
    let order = CommandOrder {
        groups: vec![Group {
            name: "Release".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let said = |edits: Vec<Change>, both: &[ProjectId]| {
        let taken = asked(&p, edits, both, Some(order.clone()));
        taken.err().map(|problems| problems[0].problem.clone())
    };
    let one = |group: &str, last: Change| {
        let group = group.to_string();
        vec![Change::Delete { group }, last]
    };
    let taken = Change::Create {
        group: "Release".into(),
    };
    let gone = Change::Delete {
        group: "Release".into(),
    };
    let there = [
        one("Release", gone.clone()),
        one("Nothing", gone),
        vec![taken],
    ];
    let answers = there.map(|edits| said(edits, &[]).unwrap());
    assert_eq!(answers[0], answers[1]);
    assert_eq!(answers[0], answers[2]);
    assert!(!answers[0].contains("Release"), "{}", answers[0]);
    // One that has the project too can list them, and hears which edit.
    let all = said(one("Nothing", Change::Sort { alphabetical: true }), &[SITE]);
    assert!(all.unwrap().starts_with("Group edit 1 failed."));
    // A position no list has is wrong wherever it is.
    let first = |group: &str| {
        let group = group.to_string();
        said(vec![Change::Reorder { group, position: 0 }], &[]).unwrap()
    };
    assert_eq!(first("Release"), first("Nothing"));
    assert!(first("Release").contains("position starting at 1"));
}

/// Items have no numbers where they show, and the edits above have.
#[test]
fn a_move_names_every_new_command_it_waits_for() {
    let p = site();
    let item = |what: Proposed| ProposedItem {
        options: Default::default(),
        project: SITE,
        note: String::new(),
        reason: "So releases are together.".into(),
        what,
    };
    let new = |label: &str| {
        item(Proposed::New {
            label: label.into(),
            line: "make".into(),
            description: String::new(),
            inputs: vec![],
        })
    };
    let waits = |names: &[&str]| {
        let edits = names.iter().map(|name| to(name, "Ungrouped")).collect();
        let proposed = [
            new("Build"),
            new("Quick one"),
            item(Proposed::Groups(edits)),
        ];
        let here = Here {
            orders: &Default::default(),
            projects: std::slice::from_ref(&p),
            custom: &[],
            from: LAPTOP,
            who: "Laptop",
            me: "Desktop",
            both: &[SITE],
        };
        let Ok(items) = take_in(&proposed, &here) else {
            panic!("turned away")
        };
        let What::Groups(plan) = &items[2].what else {
            panic!("not groups")
        };
        let review = plan.preview(&p, LAPTOP, &items[..2], None);
        review.map_err(Unfit::for_user).unwrap().waits()
    };
    assert_eq!(waits(&["API token"]), None);
    assert_eq!(
        waits(&["API token", "Quick one"]).as_deref(),
        Some("This moves `Quick one`. Accept that one first, or accept all together.")
    );
    assert_eq!(
        waits(&["Build", "Quick one", "Build"]).as_deref(),
        Some("This moves `Build` and `Quick one`. Accept those first, or accept all together.")
    );
}

/// The names of the groups in `order`, as the other computer's list has
/// them.
fn read(p: &Project, order: &CommandOrder) -> Vec<String> {
    let mut s = settings();
    s.command_order.insert(SITE, order.clone());
    let told = layouts(std::slice::from_ref(p), &s, &[SITE]);
    let answer = Response::CommandGroups(Layouts::Of(told)).made_plain(None);
    let Response::CommandGroups(Layouts::Of(told)) = answer else {
        panic!("not groups")
    };
    told[0].groups.iter().map(|g| g.name.clone()).collect()
}

/// The window keeps a group's name as it was typed, and the list a
/// program gets has it made plain.
#[test]
fn a_group_is_found_by_its_name_as_the_other_computer_reads_it() {
    let p = site();
    let typed = |name: &str| Group {
        name: name.into(),
        ..Default::default()
    };
    let mut order = CommandOrder {
        groups: vec![typed(""), typed("Checks")],
        ..Default::default()
    };
    for name in ["Release\u{200B}\u{A0}notes", "Release   notes"] {
        order.groups[0].name = name.into();
        let read = read(&p, &order);
        assert_eq!(read, ["Release notes", "Checks"], "{name:?}");
        let rename = Change::Rename {
            group: read[0].clone(),
            name: "Releases".into(),
        };
        for edits in [vec![to("API token", &read[0])], vec![rename]] {
            let items = asked(&p, edits, &[], Some(order.clone())).unwrap();
            let What::Groups(plan) = &items[0].what else {
                panic!("not groups")
            };
            let after = plan.preview(&p, LAPTOP, &[], Some(&order));
            let Ok(Review { order: after, .. }) = after else {
                panic!("unfit")
            };
            assert_ne!(after.groups[0], order.groups[0]);
            assert_eq!(after.groups[1], order.groups[1]);
        }
    }
    // One that is written just so comes first.
    let mut two = order;
    two.groups[1].name = "Release notes".into();
    let edits = vec![to("API token", "Release notes")];
    let items = asked(&p, edits, &[], Some(two.clone())).unwrap();
    let What::Groups(plan) = &items[0].what else {
        panic!("not groups")
    };
    let Ok(after) = plan.preview(&p, LAPTOP, &[], Some(&two)) else {
        panic!("unfit")
    };
    assert_eq!(after.order.groups[1].rows, [Row::Here(TOKEN)]);
}
