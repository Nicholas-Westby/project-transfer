//! What a screen reader is told of a transfer's preview: each list is a
//! list, and every box and button of a line is named after its file.

use crate::ui_support::a11y::{focused, focused_name, inside, name, nodes, takes_focus};
use crate::ui_support::batch::sync_batch;
use crate::ui_support::preview::{KEYS, button, enter, id, open, press, preview, tick};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::Key;
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, TransferState};
use project_transfer::viewer::Copies;

#[test]
fn every_box_is_named_after_its_line_and_no_two_alike() {
    let (_, h) = preview(|_| {});
    let listed = h
        .get_all_by_role(Role::CheckBox)
        .filter(|n| inside(n, Role::List));
    let boxes: Vec<String> = listed.map(|n| name(&n)).collect();
    let want = [
        "todo.txt, in app",
        "Remove folder old-sketches (312 files, 280 of them ignored), in app",
        "README.md (newer on Desktop Swift Heron), in app",
        "plants.json, in app",
    ];
    assert_eq!(boxes, want);
    let newer = h.get_by_role_and_label(Role::CheckBox, want[2]);
    assert_eq!(newer.accesskit_node().toggled(), Some(Toggled::False));
    let ticked = h.get_by_role_and_label(Role::CheckBox, want[3]);
    assert_eq!(ticked.accesskit_node().toggled(), Some(Toggled::True));
}

#[test]
fn a_screen_reader_opens_a_file_by_its_lines_button() {
    let (fake, mut h) = preview(|_| {});
    button(&h, "Open plants.json in app").click_accesskit();
    h.run();
    assert_eq!(fake.actions(), vec![open("plants.json", Copies::Both)]);
    // A folder's line opens nothing, so it offers nothing to open.
    assert!(h.query_by_label_contains("Open old-sketches").is_none());
}

#[test]
fn a_screen_reader_hears_a_list_what_its_keys_do_and_its_lines_inside_it() {
    let (_, mut h) = preview(|_| {});
    let list = h.get_by_role_and_label(Role::List, "Removed");
    assert!(takes_focus(&list));
    assert_eq!(list.accesskit_node().description().as_deref(), Some(KEYS));
    let r = list.rect();
    assert!(r.width() > 100.0 && r.height() > 30.0, "{r:?}");
    for part in [
        h.get_by_role_and_label(Role::CheckBox, "todo.txt, in app"),
        button(&h, "Open todo.txt in app"),
        button(&h, "Ignore todo.txt in app…"),
    ] {
        assert!(inside(&part, Role::List), "{}", name(&part));
        assert!(r.contains_rect(part.rect()), "{}", name(&part));
    }
    // A line reads as it looks: its box, its text, then its buttons.
    let all: Vec<String> = nodes(&h).iter().map(name).collect();
    let at = |n: &str| all.iter().position(|a| a == n).expect(n);
    let line = [
        "todo.txt, in app",
        "todo.txt",
        "Open todo.txt in app",
        "Ignore todo.txt in app…",
    ];
    assert!(line.map(at).is_sorted(), "{:?}", line.map(at));
    // With the keyboard elsewhere no line of it counts as focused.
    assert_eq!(focused_name(&h), "Ignore files…");
    enter(&mut h, "Removed");
    let at = focused(&h).expect("a line has the keyboard");
    assert_eq!(at.accesskit_node().role(), Role::CheckBox);
}

#[test]
fn in_a_batch_the_lines_say_which_project_they_are_in_and_the_keys_work() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Batch(sync_batch(s)));
    let mut h = ui_harness(fake.clone());
    // seed-catalog removes nothing, so its lists start folded away, and
    // further down than the sheet shows.
    h.get_by_label("Changes in seed-catalog").click_accesskit();
    h.run();
    h.get_by_label("Added (3 files) in seed-catalog")
        .click_accesskit();
    h.run();
    h.get_by_role_and_label(Role::CheckBox, "README.md, in seed-catalog");
    let newer = "README.md (newer on Desktop Swift Heron), in app of garden-planner";
    h.get_by_role_and_label(Role::CheckBox, newer);
    button(&h, "Open README.md in app of garden-planner");
    button(&h, "Ignore README.md in seed-catalog…");
    enter(&mut h, "Changed in garden-planner");
    h.get_by_label(KEYS);
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::Space);
    press(&mut h, Key::Enter);
    match &fake.actions()[..] {
        [unticked, Action::OpenFile(ask)] => {
            assert_eq!(unticked, &tick("plants.json", false));
            assert_eq!((ask.project, ask.rel.as_str()), (id(10), "plants.json"));
        }
        other => panic!("expected a tick and a file to open, got {other:?}"),
    }
}
