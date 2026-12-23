//! A built-in command says which computer its files come from and which
//! they go to, or whose copies it looks at: in the lists, whole and folded,
//! and before any hover. The sheets are in `between_sheets`.

use super::chains::{click, enter};
use super::compact::{H, listed, window};
use crate::ui_support::a11y::{name, nodes};
use crate::ui_support::built_in::{kept_for, offered};
use crate::ui_support::remote::{DESKTOP, LAPTOP};
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::UiState;
use project_transfer::model::CommandView;
use uuid::Uuid;

pub(super) const TO_DESKTOP: &str = "From this computer to Desktop Swift Heron";
pub(super) const FROM_DESKTOP: &str = "From Desktop Swift Heron to this computer";
pub(super) const COPIES: &str = "Between the copies on this computer and Desktop Swift Heron";
pub(super) const IT_ASKS: &str = ", when that computer asks";

pub(super) const ALL: [&str; 4] = [
    "Pull files",
    "Push files",
    "Compare project",
    "Transfer status",
];

/// What the project's list says of the row that starts with `row`, before
/// the next one starts: where it goes from and to.
fn said_of(h: &H, row: &str) -> String {
    let all = listed(h);
    let at = all.iter().position(|n| n == row);
    let at = at.unwrap_or_else(|| panic!("no {row} in {all:#?}"));
    let own = all[at + 1..].iter().take_while(|n| {
        let of_a_row = |b: &&str| *n == b || **n == format!("Run {b}");
        !ALL.iter().any(of_a_row)
    });
    let ends = |n: &&String| n.starts_with("From ") || n.starts_with("Between ");
    let own: Vec<&String> = own.filter(ends).collect();
    assert_eq!(own.len(), 1, "{row}: {own:?} in {all:#?}");
    own[0].clone()
}

#[test]
fn the_row_of_one_kept_here_says_who_starts_it_and_where_files_go() {
    let (_, h) = window(|s| kept_for(s, &[DESKTOP], false));
    let ends = [TO_DESKTOP, FROM_DESKTOP, COPIES, COPIES];
    for (row, ends) in ALL.into_iter().zip(ends) {
        assert_eq!(said_of(&h, row), format!("{ends}{IT_ASKS}"), "{row}");
    }
}

/// Lets the paired computers `may` push and pull any project, and no other.
fn allowed(s: &mut UiState, may: &[Uuid]) {
    for p in &mut s.peers {
        let may = may.contains(&p.peer.id);
        p.peer.allows.may_push_to_me = may;
        p.peer.allows.may_pull_from_me = may;
    }
}

/// One that may pull anyway does it by that, and nobody here is asked.
#[test]
fn it_names_every_ticked_computer_and_whose_transfers_you_approve() {
    let ends = "From this computer to Desktop Swift Heron or Laptop Quiet Finch, when one of \
                them asks";
    let approve = " and you approve";
    for (may, of_files, of_copies) in [
        (&[][..], approve, approve),
        (
            &[DESKTOP],
            " and, for Laptop Quiet Finch, you approve",
            approve,
        ),
        (&[DESKTOP, LAPTOP], "", approve),
    ] {
        let (_, h) = window(|s| {
            kept_for(s, &[DESKTOP, LAPTOP], true);
            allowed(s, may);
        });
        assert_eq!(said_of(&h, "Pull files"), format!("{ends}{of_files}"));
        assert!(said_of(&h, "Push files").ends_with(&format!("asks{of_files}")));
        // Looking at both copies is a leave of its own.
        assert!(said_of(&h, "Compare project").ends_with(&format!("asks{of_copies}")));
    }
    let (_, h) = window(|s| kept_for(s, &[], false));
    assert_eq!(
        said_of(&h, "Push files"),
        "From another computer to this computer, once you tick one in Edit"
    );
}

#[test]
fn the_row_of_one_offered_here_says_the_same_ends_the_other_way() {
    let (_, h) = window(offered);
    let ends = [FROM_DESKTOP, TO_DESKTOP, COPIES, COPIES];
    for (row, ends) in ALL.into_iter().zip(ends) {
        let run = format!("Run {row}");
        assert_eq!(said_of(&h, &run), ends);
        // Tab goes past the words, so the button says them too.
        let button = h.get_by_role_and_label(Role::Button, &run);
        let more = button.accesskit_node().description();
        assert_eq!(more.as_deref(), Some(ends), "{row}");
    }
}

#[test]
fn a_folded_name_says_it_without_being_opened() {
    let (_, h) = window(|s| {
        kept_for(s, &[DESKTOP], false);
        offered(s);
        s.me.command_view = CommandView::Compact;
    });
    let all = listed(&h);
    for name in [
        format!("Pull files · {TO_DESKTOP}{IT_ASKS}"),
        format!("Push files · {FROM_DESKTOP}{IT_ASKS}"),
        format!("Pull files · {FROM_DESKTOP}"),
        format!("Transfer status · {COPIES}"),
    ] {
        assert!(all.contains(&name), "{name} in {all:#?}");
    }
}

/// The labels and buttons of the sheet on top, each once: a label's text
/// is a node of its own under it.
pub(super) fn in_the_sheet(h: &H) -> Vec<String> {
    let sheet = |n: &egui_kittest::Node<'_>| {
        let mut at = Some(n.accesskit_node());
        while let Some(a) = at {
            if a.is_dialog() {
                return true;
            }
            at = a.parent();
        }
        false
    };
    let whole = |n: &egui_kittest::Node<'_>| n.accesskit_node().role() != Role::TextRun;
    let all = nodes(h).into_iter().filter(sheet).filter(whole);
    all.map(|n| name(&n)).collect()
}

#[test]
fn the_sheet_of_a_computers_commands_says_it_in_both_views() {
    let (fake, mut h) = window(offered);
    click(&mut h, "4 remote commands");
    let all = in_the_sheet(&h);
    let count = |words: &str| all.iter().filter(|n| *n == words).count();
    assert_eq!(
        (count(FROM_DESKTOP), count(TO_DESKTOP), count(COPIES)),
        (1, 1, 2)
    );

    fake.update(|s| s.me.command_view = CommandView::Compact);
    h.run_ok();
    let all = in_the_sheet(&h);
    let name = format!("Pull files · {FROM_DESKTOP}, in garden-planner");
    assert!(all.contains(&name), "{all:#?}");
}

#[test]
fn organize_says_it_beside_the_name() {
    let (_, mut h) = window(|s| {
        kept_for(s, &[DESKTOP], false);
        offered(s);
    });
    click(&mut h, "Organize");
    let all = in_the_sheet(&h);
    for name in [
        format!("Pull files · {TO_DESKTOP}{IT_ASKS}"),
        format!("Pull files · {FROM_DESKTOP}"),
        // What moves a row goes by its short name.
        "Move Pull files · Desktop Swift Heron up".into(),
    ] {
        assert!(all.contains(&name), "{name} in {all:#?}");
    }
}

#[test]
fn a_search_finds_one_by_the_computer_at_the_other_end() {
    let (_, mut h) = window(|s| kept_for(s, &[LAPTOP], false));
    enter(&mut h, "Search commands", "quiet finch");
    let all = listed(&h);
    let rows: Vec<&String> = all.iter().filter(|n| ALL.contains(&n.as_str())).collect();
    assert_eq!(rows, ALL.iter().collect::<Vec<_>>());
    assert!(
        !all.iter().any(|n| n == "Run Fetch dependencies"),
        "{all:#?}"
    );
}

/// Cut short, the text would lose its end first, which is the far computer
/// or this one.
#[test]
fn in_a_narrow_window_both_ends_show_whole() {
    for kept in [true, false] {
        let (_, mut h) = window(|s| match kept {
            true => kept_for(s, &[DESKTOP, LAPTOP], false),
            false => offered(s),
        });
        let edge = 560.0;
        // All of the list: a label out of sight has no text laid out.
        h.set_size(egui::vec2(edge, 2600.0));
        h.run_ok();
        let all = nodes(&h);
        let ends = all.iter().filter(|n| {
            let said = name(n);
            n.accesskit_node().role() == Role::Label
                && (said.starts_with("From ") || said.starts_with("Between "))
        });
        let mut lines = 0;
        for n in ends {
            // As laid out, line by line: a text cut short ends in "…".
            let runs = n
                .children()
                .filter(|r| r.accesskit_node().role() == Role::TextRun);
            let shown: String = runs.filter_map(|r| r.accesskit_node().value()).collect();
            assert_eq!(shown.trim_end(), name(n));
            assert!(n.rect().right() <= edge, "{}", name(n));
            lines += 1;
        }
        assert_eq!(lines, 4, "one for each row");
    }
}
