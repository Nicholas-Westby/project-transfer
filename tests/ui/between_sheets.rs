//! What a sheet says of a built-in command's two computers: one that grants
//! it, asks to approve it, holds a proposal of it or lists its runs.

use super::between::{ALL, COPIES, FROM_DESKTOP, IT_ASKS, TO_DESKTOP, in_the_sheet};
use super::chains::click;
use super::compact::window;
use crate::ui_support::built_in::{kept_for, offered};
use crate::ui_support::proposals::{self, proposal, waits};
use crate::ui_support::remote::DESKTOP;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Approval, PastRun, UiState};
use project_transfer::model::groups::Row;
use project_transfer::proposals::{Item, What};

/// Before anyone is ticked there, too.
#[test]
fn the_sheet_that_adds_one_says_it_of_each_computer_ticked() {
    let (_, mut h) = window(|_| ());
    click(&mut h, "Add command");
    click(&mut h, "Built-in commands");
    for (kind, ends) in [
        ("Pull files", "From this computer to each computer you tick"),
        ("Push files", "From each computer you tick to this computer"),
        (
            "Compare project",
            "Between the copies on this computer and each computer you tick",
        ),
    ] {
        click(&mut h, kind);
        h.get_by_label(ends);
    }
}

const WITHOUT: &str = ", without your approval. Turn that off under Manage paired computers.";

/// The tick for approval doesn't hold for a computer that may do it anyway.
#[test]
fn a_sheet_that_asks_for_approval_names_who_does_without() {
    for (row, does) in [("Pull files", "pull from"), ("Push files", "push to")] {
        for (gated, may) in [(true, true), (true, false), (false, true)] {
            let (_, mut h) = window(|s| {
                kept_for(s, &[DESKTOP], gated);
                s.peers[0].peer.allows.may_push_to_me = may;
                s.peers[0].peer.allows.may_pull_from_me = may;
            });
            click(&mut h, &format!("Edit {row}"));
            let said = format!("Desktop Swift Heron can {does} this computer anyway{WITHOUT}");
            let shown = h.query_by_label(&said).is_some();
            assert_eq!(shown, gated && may, "{row}, gated {gated}, may {may}");
        }
    }
}

/// Its user decides there by which way the files go.
#[test]
fn a_request_to_approve_says_it() {
    for (at, ends) in [(0, TO_DESKTOP), (1, FROM_DESKTOP), (2, COPIES)] {
        let (_, h) = window(|s| {
            kept_for(s, &[DESKTOP], true);
            let p = &s.projects[0];
            let first = p.commands.len() - ALL.len();
            let c = &p.commands[first + at];
            let ask = Approval::new(DESKTOP, "Desktop Swift Heron", p, c);
            s.approvals.push(ask.into());
        });
        let all = in_the_sheet(&h);
        assert!(all.iter().any(|n| n == ends), "{ends} in {all:#?}");
    }
}

fn propose(s: &mut UiState, item: Item) {
    let id = uuid::Uuid::from_u128(901);
    s.proposals.push(proposal(id, vec![item]));
}

#[test]
fn a_proposed_one_says_it_before_it_is_accepted() {
    for (what, ends) in [
        (What::PullFiles, TO_DESKTOP),
        (What::PushFiles, FROM_DESKTOP),
    ] {
        let (_, h) = window(|s| {
            propose(s, waits(what, "So the build has the newest files."));
        });
        h.get_by_label(&format!("Files go: {ends}"));
    }
}

/// Accepting it gives such a computer nothing it lacks, revised or not.
#[test]
fn a_proposed_one_says_when_its_computer_needs_no_approval() {
    for (what, name, does) in [
        (What::PullFiles, "Pull files", "pull from"),
        (What::PushFiles, "Push files", "push to"),
    ] {
        for may in [true, false] {
            let (_, mut h) = window(|s| {
                propose(s, waits(what.clone(), "So the build has the newest files."));
                s.peers[0].peer.allows.may_push_to_me = may;
                s.peers[0].peer.allows.may_pull_from_me = may;
            });
            let said = format!("Desktop Swift Heron can {does} this computer anyway{WITHOUT}");
            assert_eq!(h.query_by_label(&said).is_some(), may, "{does}");
            click(&mut h, &format!("Revise for {name} for garden-planner"));
            click(&mut h, "Require approval for every remote run");
            assert_eq!(h.query_by_label(&said).is_some(), may, "{does}, revised");
        }
    }
}

/// Whoever decides on it reads what the command is for.
#[test]
fn a_proposed_deletion_of_one_says_it_too() {
    let (_, h) = window(|s| {
        kept_for(s, &[DESKTOP], false);
        let all = &s.projects[0].commands;
        let c = all.iter().find(|c| c.label == "Compare project").unwrap();
        let what = What::Delete {
            command: c.id,
            label: c.label.clone(),
        };
        propose(s, waits(what, "Nothing compares them any more."));
    });
    let all = in_the_sheet(&h);
    assert!(all.contains(&format!("{COPIES}{IT_ASKS}")), "{all:#?}");
}

/// "This computer" is always the one the reader sits at.
#[test]
fn a_proposal_names_the_computer_that_may_push_already() {
    let (_, h) = window(|s| {
        kept_for(s, &[DESKTOP], false);
        proposals::new_one(s);
    });
    h.get_by_label_contains("Desktop Swift Heron can also use Push files for a project here");
}

#[test]
fn the_history_of_one_says_it_under_its_name() {
    let ran = |s: &mut UiState, row| {
        let run = PastRun::new(s.projects[0].id, row, "Requested by someone".into());
        s.history.start(run);
    };
    let (_, mut h) = window(|s| {
        kept_for(s, &[DESKTOP], false);
        let all = &s.projects[0].commands;
        let id = all.iter().find(|c| c.label == "Push files").unwrap().id;
        ran(s, Row::Here(id));
    });
    click(&mut h, "History of Push files");
    let all = in_the_sheet(&h);
    assert!(
        all.contains(&format!("{FROM_DESKTOP}{IT_ASKS}")),
        "{all:#?}"
    );

    let (_, mut h) = window(|s| {
        offered(s);
        let id = s.remote_commands[&DESKTOP][1].id;
        ran(s, Row::There(DESKTOP, id));
    });
    click(&mut h, "History of Push files on Desktop Swift Heron");
    let all = in_the_sheet(&h);
    assert!(all.iter().any(|n| n == TO_DESKTOP), "{all:#?}");
}
