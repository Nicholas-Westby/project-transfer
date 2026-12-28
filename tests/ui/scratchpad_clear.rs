//! A question about clearing notes that a program or another computer
//! changes meanwhile: it goes with words of why, and the keyboard, which
//! was on its answers, goes to where it can be asked again.

use crate::ui_support::{FakeBackend, NoPicker, SIZE, build, ui_harness};
use egui::accesskit::Live;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::scratchpad::{CHANGED, Entry, Note};
use project_transfer::ui::App;

fn entry(n: u128, text: &str) -> Entry {
    Entry {
        id: uuid::Uuid::from_u128(n),
        from: None,
        sender: None,
        at_ms: 0,
        files: vec![],
        note: Note {
            name: format!("Bed {n}"),
            text: text.into(),
        },
    }
}

#[test]
fn a_note_that_changes_while_it_is_asked_about_says_so() {
    for (ask, after, said, focus) in [
        (
            "Clear note",
            vec![entry(1, "Mint and basil"), entry(2, "Peas")],
            "The note changed. Review it before clearing it.",
            "Clear note",
        ),
        (
            "Clear note",
            vec![entry(2, "Peas"), entry(3, "Beans")],
            "The note is cleared already.",
            "Note name",
        ),
        (
            "Clear all notes",
            vec![entry(1, "Mint and basil"), entry(2, "Peas")],
            "The notes changed. Review them before clearing them all.",
            "Clear all notes",
        ),
        // One more came, and the note that is open is as it was.
        (
            "Clear all notes",
            vec![entry(1, "Mint"), entry(2, "Peas"), entry(3, "Beans")],
            "The notes changed. Review them before clearing them all.",
            "Clear all notes",
        ),
        // One left: there is no such button for it.
        (
            "Clear all notes",
            vec![entry(1, "Mint")],
            "The notes changed. Review them before clearing them all.",
            "Note name",
        ),
    ] {
        let f = FakeBackend::seeded();
        f.update(|s| s.scratchpad = vec![entry(1, "Mint"), entry(2, "Peas")].into());
        let mut h = ui_harness(f.clone());
        h.get_by_label("Scratchpad (2)").click();
        h.run_ok();
        h.get_by_label(ask).click();
        h.run_ok();
        h.get_by_label_contains("on this computer?");
        f.update(|s| s.scratchpad = after.into());
        h.run_ok();
        assert!(h.query_by_label_contains("on this computer?").is_none());
        let why = h.get_by_label(said).accesskit_node();
        assert_ne!(why.live(), Live::Off, "{said} is not said");
        let mut named = h.get_all_by_label(focus);
        let on = named.any(|n| n.accesskit_node().is_focused());
        assert!(on, "after {said} the keyboard is not on {focus}");
        assert!(f.actions().is_empty(), "{:?}", f.actions());
    }
}

/// The words of a refusal are about the question before.
#[test]
fn asking_again_takes_the_last_answer_away() {
    for size in [[450.0, 300.0], SIZE] {
        let f = FakeBackend::seeded();
        f.update(|s| s.scratchpad = vec![entry(1, "Mint"), entry(2, "Peas")].into());
        let mut h = build(f.clone(), Box::new(NoPicker), size, 1.0, false);
        let click = |h: &mut Harness<'static, App>, name: &str| {
            h.get_by_label(name).click_accesskit();
            h.run_ok();
        };
        click(&mut h, "Scratchpad (2)");
        click(&mut h, "Clear all notes");
        click(&mut h, "Confirm clear all");
        let Some(Action::Scratchpad(id, _)) = f.actions().pop() else {
            panic!("{:?}", f.actions())
        };
        f.update(|s| s.scratch_result = Some((id, Err(CHANGED.into()))));
        h.run_ok();
        h.get_by_label(CHANGED);
        click(&mut h, "Clear all notes");
        h.get_by_label_contains("Clear all 2 notes on this computer?");
        assert!(h.query_by_label(CHANGED).is_none(), "{size:?}");
    }
}
