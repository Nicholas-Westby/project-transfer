//! Pairing: asking another computer, the code both show, waiting for its
//! answer, and the prompt that answers one.

use super::super::with_pair_prompt;
use super::{FakeBackend, shot};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{OutgoingPairView, PairState, PromptState};
use project_transfer::transfer::projects::now_ms;
use project_transfer::ui::App;
use std::path::Path;

pub fn all(dir: &Path) {
    let none = |_: &mut Harness<'static, App>| {};
    shot(dir, "10-pair-setup", FakeBackend::seeded(), |h| {
        super::super::open_computers(h);
        h.get_by_label("Pair Mini Brisk Lynx").click_accesskit();
    });
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.pairing = Some(OutgoingPairView {
            target_name: "Mini Brisk Lynx".into(),
            code: Some("481 205".into()),
            state: PairState::Confirm,
            other_accepted: false,
            answer_by_ms: Some(now_ms() + 101_500),
        })
    });
    shot(dir, "11-pair-confirm", f, none);
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.pairing = Some(OutgoingPairView {
            target_name: "Mini Brisk Lynx".into(),
            code: Some("481 205".into()),
            state: PairState::Waiting,
            other_accepted: false,
            answer_by_ms: None,
        })
    });
    shot(dir, "11b-pair-waiting", f, none);
    let f = FakeBackend::seeded();
    f.update(|s| {
        with_pair_prompt(s);
        s.pair_prompt.as_mut().unwrap().answer_by_ms = Some(now_ms() + 20_500);
    });
    shot(dir, "12-pair-prompt", f, none);
    let f = FakeBackend::seeded();
    f.update(|s| {
        with_pair_prompt(s);
        if let Some(p) = &mut s.pair_prompt {
            p.state = PromptState::Waiting;
        }
    });
    shot(dir, "12b-pair-prompt-waiting", f, none);
}
