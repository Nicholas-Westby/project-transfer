//! Environment, the built-in command: the sheet that adds it, its rows and
//! what it prints, and another computer that asks for it.

use super::{FakeBackend, shot, shot_at};
use crate::ui_support::built_in::{environment, environment_ran};
use crate::ui_support::proposals;
use crate::ui_support::remote::{DESKTOP, LAPTOP};
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Approval, UiState};
use project_transfer::model::CommandView;
use project_transfer::proposals::What;
use std::path::Path;
use std::sync::Arc;

fn with(set: impl FnOnce(&mut UiState)) -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(set);
    f
}

/// It ran here, and Desktop Swift Heron offers its own.
fn both(s: &mut UiState) {
    environment(s, &[DESKTOP, LAPTOP]);
    environment_ran(s);
}

pub fn all(dir: &Path) {
    const TALL: [f32; 2] = [1100.0, 1300.0];
    shot(dir, "75-environment-add", FakeBackend::seeded(), |h| {
        for label in ["Add command", "Built-in commands", "Environment"] {
            h.get_by_label(label).click_accesskit();
            h.run_ok();
        }
        h.get_by_label("Desktop Swift Heron").click_accesskit();
    });
    shot_at(dir, "75b-environment-rows", with(both), TALL, |h| {
        h.get_by_label_contains("Output of Environment")
            .click_accesskit();
    });
    let compact = |s: &mut UiState| {
        both(s);
        s.me.command_view = CommandView::Compact;
    };
    shot_at(
        dir,
        "75c-environment-compact",
        with(compact),
        [560.0, 1300.0],
        |_| {},
    );
    let asked = with(|s| {
        environment(s, &[DESKTOP]);
        let p = &s.projects[0];
        let c = p.commands.last().unwrap();
        let ask = Approval::new(DESKTOP, "Desktop Swift Heron", p, c);
        s.approvals.push(ask.into());
    });
    shot(dir, "75d-environment-approval", asked, |_| {});
    let proposed = with(|s| {
        let reason = "So I build the app for the Rust version you have.";
        let item = proposals::waits(What::Environment, reason);
        let id = uuid::Uuid::from_u128(902);
        s.proposals.push(proposals::proposal(id, vec![item]));
    });
    shot(dir, "75e-environment-proposal", proposed.clone(), |_| {});
    shot(dir, "75f-environment-revised", proposed, |h| {
        h.get_by_label("Revise for Environment for garden-planner")
            .click_accesskit();
    });
}
