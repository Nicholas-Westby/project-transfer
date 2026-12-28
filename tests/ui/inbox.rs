//! Notes in the inbox: what a line says of one, and that it opens that one.
//! And what a push that came offers.

use super::chains::click;
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::core::Arrival;
use project_transfer::scratchpad::files::Attached;
use project_transfer::scratchpad::{Entry, Note};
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
    Entry {
        id: Uuid::from_u128(n),
        from: Some(Uuid::from_u128(2)),
        sender: Some("Desktop Swift Heron".into()),
        at_ms: 0,
        files: files.iter().map(file).collect(),
        note: Note {
            name: name.into(),
            text: format!("The text of {name}"),
        },
    }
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
