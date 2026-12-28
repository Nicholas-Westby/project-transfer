//! Names in the project list: one too long for the list is cut short, and
//! shows in full when the pointer rests on its row or the keyboard is on it.

use crate::ui_support::drawn::{cut, leftmost};
use crate::ui_support::seed::now_ms;
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Checked;
use project_transfer::transfer::check::Found;
use std::sync::Arc;
use uuid::Uuid;

const LONG: &str = "a-project-whose-name-is-far-too-long-for-the-list";

/// The seed with tide-tables, listed second and not shown, renamed LONG.
fn long_named() -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.projects[1].name = LONG.into());
    fake
}

#[test]
fn a_cut_off_name_shows_in_full_on_hover() {
    let mut h = build(long_named(), Box::new(NoPicker), SIZE, 1.0, false);
    assert!(cut(&h).iter().any(|t| t == LONG), "the list cuts it");
    leftmost(&h, LONG).hover();
    h.run();
    assert_eq!(h.query_all_by_label(LONG).count(), 2, "no tooltip with it");
}

#[test]
fn a_name_that_fits_has_no_tooltip() {
    let mut h = build(FakeBackend::seeded(), Box::new(NoPicker), SIZE, 1.0, false);
    leftmost(&h, "tide-tables").hover();
    h.run();
    assert_eq!(h.query_all_by_label("tide-tables").count(), 1);
}

#[test]
fn a_cut_off_name_with_a_box_to_tick_shows_in_full_on_hover() {
    let mut h = build(long_named(), Box::new(NoPicker), SIZE, 1.0, false);
    h.get_by_label("Select").click();
    h.run();
    assert!(cut(&h).iter().any(|t| t == LONG), "the list cuts it");
    leftmost(&h, LONG).hover();
    h.run();
    assert_eq!(h.query_all_by_label(LONG).count(), 2, "no tooltip with it");
}

#[test]
fn a_cut_off_name_with_a_mark_shows_both_on_hover_and_with_the_keyboard() {
    let fake = long_named();
    let tide = Uuid::from_u128(11);
    fake.update(|s| {
        s.me.watch.starred = vec![tide];
        let found = Ok(Found::Same);
        let at_ms = now_ms() - 60_000;
        s.changes.checked.insert(
            tide,
            Checked {
                at_ms,
                found,
                list: Default::default(),
            },
        );
    });
    for keyboard in [false, true] {
        let mut h = build(fake.clone(), Box::new(NoPicker), SIZE, 1.0, false);
        // Screen readers hear the name, then what the mark means, once.
        let node = h.get_by_label_contains(LONG);
        let row = node.accesskit_node().label().unwrap();
        let said = row.strip_prefix(&format!("{LONG}. ")).unwrap().to_string();
        match keyboard {
            true => node.focus(),
            false => node.hover(),
        }
        h.run();
        // On the row itself and in the tooltip.
        for part in [LONG, &said] {
            let shown = h.query_all_by_label_contains(part).count();
            assert_eq!(shown, 2, "{part:?} with the keyboard: {keyboard}");
        }
        let row = h.get_by_label(&row);
        assert_eq!(row.accesskit_node().description(), None);
    }
}
