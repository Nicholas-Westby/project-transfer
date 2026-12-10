//! A pairing request says how long it waits for an answer, lets its reader
//! ask for more time, and says so to a screen reader when time is short.

mod ui_support;

use egui::accesskit::Live;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, OutgoingPairView, PairState};
use project_transfer::transfer::projects::now_ms;
use ui_support::{FakeBackend, ui_harness, with_pair_prompt};

fn asked(left_ms: i64) -> std::sync::Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        with_pair_prompt(s);
        if let Some(p) = &mut s.pair_prompt {
            p.answer_by_ms = Some(now_ms() + left_ms);
        }
    });
    fake
}

/// A line that starts and ends with these words.
fn says(h: &egui_kittest::Harness<'_, project_transfer::ui::App>, start: &str, end: &str) {
    let line = h.get_by_label_contains(start).accesskit_node();
    // A label's words are its value.
    let text = line.value().or(line.label()).unwrap_or_default();
    assert!(text.ends_with(end), "{text}");
}

#[test]
fn a_request_says_how_long_it_waits_and_gives_more_time() {
    let fake = asked(90_500);
    let mut h = ui_harness(fake.clone());
    // The minute only: a loaded machine may take a second to draw it.
    says(&h, "This request ends in 1:", " unless you answer.");
    assert!(h.query_by_label_contains("seconds left").is_none());
    h.get_by_label("More time").click();
    h.run();
    assert!(fake.actions().contains(&Action::MorePairTime));
}

#[test]
fn a_request_near_its_end_says_so_without_being_asked() {
    let h = ui_harness(asked(20_500));
    let soon = h.get_by_label("Less than 30 seconds left to answer.");
    assert_eq!(soon.accesskit_node().live(), Live::Polite);
}

#[test]
fn the_code_check_here_says_how_long_it_waits_too() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.pairing = Some(OutgoingPairView {
            target_name: "Mini Brisk Lynx".into(),
            code: Some("481 205".into()),
            state: PairState::Confirm,
            other_accepted: false,
            answer_by_ms: Some(now_ms() + 61_500),
        });
    });
    let mut h = ui_harness(fake.clone());
    says(&h, "Pairing ends in 1:", " unless you answer.");
    h.get_by_label("More time").click();
    h.run();
    assert!(fake.actions().contains(&Action::MorePairTime));
}
