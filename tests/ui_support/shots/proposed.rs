//! A proposed command with options, that revised, a change that makes a
//! command stricter, ignore rules, and the box in Settings for how its
//! user likes proposals. `UI_SHOTS_ONLY=54` renders only these.

use super::{FakeBackend, shot};
use crate::ui_support::proposed::{ignore_rules, stricter, with_options};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::UiState;
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;

type Window = Harness<'static, App>;

fn with(set: impl FnOnce(&mut UiState)) -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(set);
    f
}

/// A second on, so Accept takes a click.
pub(super) fn settled(h: &mut Window) {
    h.run_steps(5);
    h.run_ok();
}

pub fn all(dir: &Path) {
    let end = |h: &mut Window| {
        settled(h);
        h.get_by_label("Accept").scroll_to_me();
    };
    shot(dir, "54-proposal-options", with(with_options), settled);
    shot(dir, "54b-proposal-options-end", with(with_options), |h| {
        settled(h);
        h.get_by_label("Approval: you approve each run")
            .scroll_to_me();
    });
    let revise = |h: &mut Window| {
        h.get_by_label("Revise for Tag release in garden-planner")
            .click_accesskit();
        settled(h);
    };
    shot(
        dir,
        "54c-proposal-options-revise",
        with(with_options),
        revise,
    );
    shot(dir, "54d-proposal-options-group", with(with_options), |h| {
        revise(h);
        h.get_by_label("Group · Build > Release (new)")
            .click_accesskit();
    });
    shot(dir, "54e-proposal-stricter", with(stricter), end);
    shot(dir, "54f-proposal-ignores", with(ignore_rules), |h| {
        settled(h);
        h.get_by_label("Ignore app/reports/").click_accesskit();
    });
    shot(
        dir,
        "54g-settings-preferences",
        FakeBackend::seeded(),
        |h| {
            h.get_by_label("Settings").click_accesskit();
            h.run_ok();
            super::fixed_address(h);
            h.get_by_role_and_label(Role::MultilineTextInput, "How you like proposed commands")
                .scroll_to_me();
        },
    );
}
