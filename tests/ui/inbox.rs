//! Notes in the inbox: what a line says of one, and that it opens that one.
//! And what a push that came offers.

use super::chains::click;
use crate::ui_support::{FakeBackend, notes, ui_harness};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::core::Arrival;
use project_transfer::scratchpad::Entry;
use project_transfer::scratchpad::files::Attached;
use std::sync::Arc;
use uuid::Uuid;

/// A note of Desktop Swift Heron's with `files`, by whether each is a folder.
fn note(n: u128, name: &str, files: &[bool]) -> Entry {
    let file = |&folder| Attached {
        name: "beds".into(),
        path: "/tmp/beds".into(),
        folder,
        bytes: Some(1),
        files: Some(1),
        kept: None,
    };
    let from = Some((Uuid::from_u128(2), "Desktop Swift Heron"));
    let mut note = notes::note(n, from, name, &format!("The text of {name}"));
    note.now.files = files.iter().map(file).collect();
    note
}

/// A push that only brought new files left nothing to restore.
#[test]
fn restoring_is_offered_only_where_a_push_replaced_something() {
    for kept in [0, 2] {
        let f = FakeBackend::seeded();
        f.update(|s| {
            s.arrivals = vec![Arrival {
                id: Uuid::from_u128(1),
                at_ms: 0,
                project: s.projects[0].id,
                project_name: s.projects[0].name.clone(),
                from: "Desktop Swift Heron".into(),
                files: 3,
                removed: 0,
                kept,
                failed: 0,
                asked: false,
            }];
        });
        let mut h = ui_harness(f);
        click(&mut h, "Inbox. 1 waiting");
        h.get_by_label("Desktop Swift Heron pushed 3 files to garden-planner on this computer");
        let restore = h.query_by_label("Restore replaced files… garden-planner");
        assert_eq!(restore.is_some(), kept > 0, "{kept} kept");
    }
}

#[test]
fn open_note_opens_that_note_and_the_others_stay_new() {
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.scratchpad = Arc::new(vec![
            note(1, "Seed list", &[]),
            note(2, "Shed sketch", &[false, true, false]),
            note(3, "Tap plan", &[true]),
        ]);
    });
    let mut h = ui_harness(f);
    click(&mut h, "Inbox. 3 waiting");
    h.get_by_label("Desktop Swift Heron sent “Seed list”");
    h.get_by_label("Desktop Swift Heron sent “Shed sketch” with 2 files and 1 folder");
    h.get_by_label("Desktop Swift Heron sent “Tap plan” with 1 folder");
    click(&mut h, "Open note Shed sketch");
    let name = h.get_by_role_and_label(Role::TextInput, "Note name");
    assert_eq!(name.value().as_deref(), Some("Shed sketch"));
    click(&mut h, "Close");
    click(&mut h, "Inbox. 2 waiting");
    assert!(h.query_by_label("Open note Shed sketch").is_none());
    h.get_by_label("Open note Tap plan");
}

#[test]
fn clear_all_leaves_an_approval_for_later() {
    let f = crate::ui_support::shots::home::waiting();
    f.update(|s| {
        let p = &s.projects[0];
        let a = project_transfer::core::Approval::new(
            crate::ui_support::remote::DESKTOP,
            "Desktop Swift Heron",
            p,
            &p.commands[1],
        );
        s.approvals.push(a.into());
    });
    let mut h = ui_harness(f.clone());
    click(&mut h, "Decide later");
    click(&mut h, "Inbox. 3 waiting");
    click(&mut h, "Clear all");
    assert_eq!(
        f.actions(),
        vec![project_transfer::core::Action::DismissArrivals(vec![
            Uuid::from_u128(71)
        ])]
    );
    f.update(|s| s.arrivals.clear());
    h.run_ok();
    assert!(h.query_by_label("Open note Seed list").is_none());
    assert!(h.query_by_label("Clear all").is_none());
    click(&mut h, "Review Fetch dependencies for Desktop Swift Heron");
    h.get_by_label("Approve remote request?");
}

#[test]
fn a_pairing_request_can_wait_while_using_the_app() {
    let f = FakeBackend::seeded();
    f.update(crate::ui_support::with_pair_prompt);
    let mut h = ui_harness(f.clone());
    click(&mut h, "Decide later");
    click(&mut h, "Home");
    click(&mut h, "Inbox. 1 waiting");
    click(&mut h, "Review the pairing with Mini Brisk Lynx");
    h.get_by_label("Decline");
    assert!(f.actions().is_empty());
}

/// A press on its way was meant for what showed before.
#[test]
fn clear_all_leaves_what_came_right_before_it() {
    let push = |n: u128, s: &mut project_transfer::core::UiState| {
        let of = &s.projects[0];
        let new = Arrival {
            id: Uuid::from_u128(n),
            at_ms: 0,
            project: of.id,
            project_name: of.name.clone(),
            from: "Desktop Swift Heron".into(),
            files: 3,
            removed: 0,
            kept: 0,
            failed: 0,
            asked: false,
        };
        s.arrivals.insert(0, new);
    };
    let f = FakeBackend::seeded();
    f.update(|s| {
        push(1, s);
        s.scratchpad = Arc::new(vec![note(3, "Seed list", &[])]);
    });
    let mut h = ui_harness(f.clone());
    click(&mut h, "Inbox. 2 waiting");
    f.update(|s| {
        push(2, s);
        let notes = Arc::make_mut(&mut s.scratchpad);
        notes.push(note(4, "Tap plan", &[]));
    });
    h.step();
    h.get_by_label("Clear all").click_accesskit();
    h.step();
    let cleared = |n: &[u128]| {
        let ids = n.iter().map(|n| Uuid::from_u128(*n)).collect();
        project_transfer::core::Action::DismissArrivals(ids)
    };
    assert_eq!(f.actions(), [cleared(&[1])]);
    f.update(|s| s.arrivals.truncate(1));
    h.run_steps(6);
    assert!(h.query_by_label("Open note Seed list").is_none());
    h.get_by_label("Open note Tap plan");
    click(&mut h, "Clear all");
    assert_eq!(f.actions(), [cleared(&[1]), cleared(&[2])]);
    assert!(h.query_by_label("Open note Tap plan").is_none());
}
