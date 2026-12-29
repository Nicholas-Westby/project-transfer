//! What a note held before, beside what it holds now.
use super::chains::click;
use crate::ui_support::a11y::focused_name;
use crate::ui_support::notes::{note, texts};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::scratchpad::{Author, Change, Done, Entry};
use project_transfer::ui::App;
use std::sync::Arc;
use uuid::Uuid;

type H = Harness<'static, App>;

pub fn desk() -> Author {
    Author::Computer {
        id: Uuid::from_u128(2),
        name: "Desktop Swift Heron".into(),
    }
}

/// A note that came from the other computer, was edited here and replaced
/// by a program.
pub fn thrice() -> Entry {
    let from = Some((Uuid::from_u128(2), "Desktop Swift Heron"));
    let mut e = note(20, from, "Garden plan", "Mint\nPeas");
    e.write(Author::User, texts("Garden plan", "Basil\nPeas"), vec![], 1);
    let last = texts("Beds", "Basil\nPeas\nSage");
    e.write(Author::Program, last, vec![], 2);
    e
}

pub fn open(e: Entry) -> (Arc<FakeBackend>, H) {
    let f = FakeBackend::seeded();
    f.update(|s| s.scratchpad = vec![e].into());
    let mut h = ui_harness(f.clone());
    click(&mut h, "Scratchpad (1)");
    (f, h)
}

/// The note as something else has it from now on.
pub fn becomes(f: &FakeBackend, h: &mut H, change: impl FnOnce(&mut Entry)) {
    f.update(|s| change(&mut Arc::make_mut(&mut s.scratchpad)[0]));
    h.run_ok();
}

pub fn asked(f: &FakeBackend) -> (Uuid, Change) {
    match f.actions().last().cloned() {
        Some(Action::Scratchpad(id, change)) => (id, change),
        other => panic!("{other:?}"),
    }
}

/// Clicks `version` in the list of the older or the newer ones.
pub fn choose(h: &mut H, which: &str, version: &str) {
    h.get_by_label_contains(&format!("Choose the {which} version"))
        .click_accesskit();
    h.run_ok();
    let label = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().unwrap_or_default();
    let all = h.get_all_by_role(Role::MenuItemRadio);
    let its: Vec<_> = all.filter(|n| label(n).starts_with(version)).collect();
    assert_eq!(its.len(), 1, "{version}");
    its[0].click_accesskit();
}

#[test]
fn the_newest_version_shows_beside_the_one_before_it() {
    let (_f, mut h) = open(thrice());
    h.get_by_label("Versions (3)").focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    h.get_by_label("Versions of Beds");
    // With one difference there is no next one to go to.
    assert_eq!(focused_name(&h), "Wrap lines");
    h.get_by_label_contains("Version 2 · written here");
    h.get_by_label_contains("Version 3 (newest) · by a program here");
    h.get_by_label("1 difference: line 3 in version 3.");
    // Only the names differ, so each is said.
    h.get_by_label("Named “Garden plan”.");
    h.get_by_label("Named “Beds”.");
    // Escape shuts this sheet alone, and the keyboard is on what opened it.
    h.key_press(Key::Escape);
    h.run_ok();
    assert!(h.query_by_label("Versions of Beds").is_none());
    assert_eq!(focused_name(&h), "Versions (3)");
    // Clearing the note takes them all.
    click(&mut h, "Clear note");
    h.get_by_label_contains("Clear this note and its 2 earlier versions on this computer?");
}

#[test]
fn a_note_that_never_changed_has_no_versions_to_show() {
    let (_f, h) = open(note(20, None, "Garden plan", "Mint"));
    assert!(h.query_by_label_contains("Versions").is_none());
}

#[test]
fn any_two_versions_can_be_chosen_the_older_on_the_left() {
    let (_f, mut h) = open(thrice());
    click(&mut h, "Versions (3)");
    choose(&mut h, "older", "Version 1 ");
    h.run_ok();
    h.get_by_label("Restore version 1");
    h.get_by_label("2 differences: line 1 and line 3 in version 3.");
    // The left one can only be older than the right one.
    choose(&mut h, "newer", "Version 2 ");
    h.run_ok();
    h.get_by_label_contains("Version 1 · from Desktop Swift Heron");
    h.get_by_label("1 difference: line 1.");
    choose(&mut h, "newer", "Version 3 ");
    h.run_ok();
    h.get_by_label("Restore version 1");
}

#[test]
fn a_line_break_at_the_end_is_no_difference_that_the_texts_show() {
    let mut e = note(20, None, "Beds", "Mint\nPeas");
    e.write(Author::User, texts("Beds", "Mint\nPeas\n"), vec![], 1);
    let (_f, mut h) = open(e);
    click(&mut h, "Versions (2)");
    h.get_by_label("The lines are the same in both. Only the line break at the end differs.");
}

/// Texts that scroll take room for their bar, and one that is the same in
/// both has no buttons over it: neither may show a frame of the lists where
/// they stood before.
#[test]
fn no_frame_shows_the_lists_out_of_line_with_the_texts() {
    let rows = |last: &str| "Water the beds.\n".repeat(60) + last;
    let mut e = note(20, None, "Beds", &rows("Mint"));
    for text in [rows("Basil"), "Peas".into(), rows("Basil"), rows("Basil")] {
        let name = format!("Beds {}", e.now.number);
        e.write(Author::User, texts(&name, &text), vec![], 1);
    }
    let (_f, mut h) = open(e);
    click(&mut h, "Versions (5)");
    for (which, version) in [
        ("newer", "Version 3 "),
        ("newer", "Version 4 "),
        ("older", "Version 1 "),
        ("newer", "Version 5 "),
        ("older", "Version 4 "),
    ] {
        choose(&mut h, which, version);
        let list = format!("Choose the {which} version");
        let mut frames = vec![];
        for _ in 0..6 {
            h.step();
            let its = h.get_by_label_contains(&list);
            if its.accesskit_node().label().unwrap().starts_with(version) {
                let newer = h.get_by_label_contains("Choose the newer version");
                frames.push([its.rect(), newer.rect()]);
            }
        }
        assert!(frames.len() > 3, "{version}: {frames:?}");
        let same = frames.iter().all(|f| *f == frames[0]);
        assert!(same, "{version}: {frames:#?}");
    }
    h.get_by_label("The text is the same in both.");
}

#[test]
fn an_earlier_version_comes_back_as_the_newest() {
    let (f, mut h) = open(thrice());
    click(&mut h, "Versions (3)");
    click(&mut h, "Restore version 2");
    let (job, change) = asked(&f);
    assert_eq!(change, Change::BringBack(Uuid::from_u128(20), 2));
    assert!(h.query_by_label("Versions of Beds").is_none());
    f.update(|s| {
        let e = &mut Arc::make_mut(&mut s.scratchpad)[0];
        assert!(e.bring_back(2, 3));
        s.scratch_result = Some((job, Ok(Done::Saved(e.id, 4))));
    });
    h.run_ok();
    h.get_by_label("Version 2 is back, as version 4.");
    assert_eq!(focused_name(&h), "Versions (4)");
    click(&mut h, "Versions (4)");
    h.get_by_label_contains("Version 4, version 2 again (newest) · written here");
    // There is nothing to bring back that the note holds already.
    click(&mut h, "Close");
    becomes(&f, &mut h, |e| {
        e.write(Author::User, texts("Beds", "Peas"), vec![], 4);
        e.bring_back(4, 5);
    });
    click(&mut h, "Versions (6)");
    h.get_by_label("Restore version 5");
}
