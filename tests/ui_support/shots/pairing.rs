//! Pairing: asking another computer, the code both show, waiting for its
//! answer, and the prompt that answers one.

use super::super::{with_older_pairing, with_pair_again_prompt, with_pair_prompt};
use super::{FakeBackend, shot, shot_at};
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
    f.update(|s| s.discovered.clear());
    shot(dir, "10b-computers-nobody-new", f, |h| {
        super::super::open_computers(h);
        super::fixed_address(h);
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
    again(dir);
}

/// With a computer whose pairing is from before the present keys.
fn again(dir: &Path) {
    let older = || {
        let f = FakeBackend::seeded();
        f.update(with_older_pairing);
        f
    };
    shot(dir, "12c-pair-again-main", older(), |_| {});
    shot(dir, "12d-pair-again-menu", older(), |h| {
        h.get_by_role(egui::accesskit::Role::ComboBox).click();
    });
    shot(dir, "12e-pair-again-computers", older(), |h| {
        super::super::open_computers(h);
        super::fixed_address(h);
    });
    shot(dir, "12f-pair-again-setup", older(), |h| {
        h.get_by_label("Pair again").click_accesskit();
    });
    let f = FakeBackend::seeded();
    f.update(with_pair_again_prompt);
    shot(dir, "12g-pair-again-prompt", f, |_| {});
    // The bar runs out of room for the link here, which leaves the menu.
    let small = [550.0, 360.0];
    shot_at(dir, "12h-pair-again-main-550x360", older(), small, |_| {});
    shot_at(dir, "12i-pair-again-setup-550x360", older(), small, |h| {
        h.get_by_role(egui::accesskit::Role::ComboBox).click();
        h.run_ok();
        h.get_by_label("Pair Desktop Swift Heron again…").click();
    });
}
