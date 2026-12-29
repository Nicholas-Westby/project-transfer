//! Sending a few of many files: the box that has a preview start with
//! nothing ticked, the field that finds lines, and ticking all it finds.

use crate::ui_support::{FakeBackend, sample_preview, ui_harness};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, TransferState};
use project_transfer::ui::App;
use std::sync::Arc;

type H = Harness<'static, App>;

fn click(h: &mut H, label: &str) {
    h.get_by_label(label).click();
    h.run_ok();
}

fn find(h: &mut H, text: &str) {
    h.get_by_label("Find files").focus();
    h.run_ok();
    h.get_by_label("Find files").type_text(text);
    h.run_ok();
}

fn choosing() -> (Arc<FakeBackend>, H) {
    let f = FakeBackend::seeded();
    f.update(|s| {
        let mut p = sample_preview(s);
        p.request.only_chosen = true;
        p.description = false;
        p.folders.iter_mut().for_each(|f| f.untick_all());
        s.transfer = TransferState::Ready(p);
    });
    let h = ui_harness(f.clone());
    (f, h)
}

#[test]
fn the_box_holds_for_one_transfer() {
    let f = FakeBackend::seeded();
    let mut h = ui_harness(f.clone());
    click(&mut h, "Choose files");
    for want in [true, false] {
        click(&mut h, "Push to Desktop Swift Heron");
        let actions = f.actions();
        let Some(Action::Prepare(req)) = actions.last() else {
            panic!("{actions:?}")
        };
        assert_eq!(req.only_chosen, want);
    }
}

/// The list on the project's page had its line, which this doesn't.
#[test]
fn it_says_whether_the_description_goes_too() {
    let (f, mut h) = choosing();
    h.get_by_label(
        "Only the files you tick go. The description and the commands stay as they are.",
    );
    f.update(|s| {
        let TransferState::Ready(p) = &mut s.transfer else {
            unreachable!()
        };
        p.description = true;
    });
    h.run_ok();
    h.get_by_label("Only the files you tick go with it. The commands stay as they are.");
    h.get_by_label("Push the description to Desktop Swift Heron");
}

#[test]
fn nothing_goes_until_a_line_is_ticked() {
    let (_, h) = choosing();
    h.get_by_label("Nothing is ticked yet. Tick a file to push it.");
    let push = h.get_by_label("Push 0 file changes to Desktop Swift Heron");
    assert!(push.accesskit_node().is_disabled());
}

#[test]
fn ticking_what_a_search_found_leaves_the_rest() {
    let (f, mut h) = choosing();
    find(&mut h, "readme");
    h.get_by_label("Changed (1 found)");
    click(&mut h, "Tick found");
    let actions = f.actions();
    let Some(Action::TickLines { lines, ticked, .. }) = actions.last() else {
        panic!("{actions:?}")
    };
    let rels: Vec<&str> = lines.iter().map(|l| l.1.as_str()).collect();
    assert_eq!((rels, *ticked), (vec!["README.md"], true));
}

#[test]
fn escape_clears_the_search_and_then_closes_the_preview() {
    let (f, mut h) = choosing();
    find(&mut h, "nothing like it");
    h.get_by_label("No files match. Try other words or clear the search.");
    h.key_press(egui::Key::Escape);
    h.run_ok();
    assert!(f.actions().is_empty(), "{:?}", f.actions());
    h.get_by_label("Tick all");
}

#[test]
fn escape_clears_the_search_from_wherever_the_keyboard_is() {
    for found in ["Tick found", "Tour · Preview"] {
        let (f, mut h) = choosing();
        find(&mut h, "readme");
        h.get_by_label(found).focus();
        h.run_ok();
        // The ticks made with the search are lost if the sheet closes.
        h.key_press(egui::Key::Escape);
        h.run_ok();
        assert!(f.actions().is_empty(), "{found}: {:?}", f.actions());
        h.get_by_label("Tick all");
        h.key_press(egui::Key::Escape);
        h.run_ok();
        assert_eq!(f.actions(), [Action::CancelTransfer], "{found}");
    }
}

#[test]
fn a_mouse_click_on_tick_found_keeps_the_search_for_escape() {
    let (f, mut h) = choosing();
    find(&mut h, "readme");
    click(&mut h, "Tick found");
    let ticked = f.actions().len();
    h.key_press(egui::Key::Escape);
    h.run_ok();
    assert_eq!(f.actions().len(), ticked, "{:?}", f.actions());
    h.get_by_label("Tick all");
}
