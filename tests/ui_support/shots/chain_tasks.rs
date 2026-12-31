//! Chains with steps that the app does itself: the menu that has them, the
//! editor, the sheets that run and view one, a run and a proposal.
//! `UI_SHOTS_ONLY=76` renders only these.

use super::{FakeBackend, shot, shot_at};
use crate::ui_support::SMALLEST;
use crate::ui_support::chain_tasks::{offered, proposed, under_way, with_hand_over};
use crate::ui_support::remote::LAPTOP;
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

fn click(h: &mut Window, name: &str) {
    h.get_all_by_label(name)
        .last()
        .unwrap_or_else(|| panic!("missing {name}"))
        .click_accesskit();
    h.run_ok();
}

pub fn all(dir: &Path) {
    let mine = || with(|s| with_hand_over(s, &[]));
    let edit = |h: &mut Window| click(h, "Edit Hand over");
    let add = |h: &mut Window| {
        edit(h);
        h.get_by_label("+ Add step for the chain").scroll_to_me();
        h.run_ok();
        click(h, "+ Add step for the chain");
    };
    let page = |h: &mut Window| {
        add(h);
        click(h, "Built-in commands");
    };
    let typed = |h: &mut Window| {
        add(h);
        h.event(egui::Event::Text("sync".into()));
        h.run_ok();
    };
    let tall = [1100.0, 1300.0];
    shot(dir, "76-tasks-pick", mine(), page);
    shot(dir, "76b-tasks-typed", mine(), typed);
    shot_at(dir, "76c-tasks-steps", mine(), tall, edit);
    let shared = with(|s| with_hand_over(s, &[LAPTOP]));
    shot_at(dir, "76d-tasks-steps-shared", shared, tall, edit);
    shot_at(dir, "76e-tasks-smallest", mine(), SMALLEST, |h| {
        edit(h);
        let push = "Replace changes made on Desktop Swift Heron for step 3.2";
        h.get_by_label(push).scroll_to_me();
        h.run_ok();
    });
    let run = |h: &mut Window| click(h, "Run Hand over");
    shot_at(dir, "76f-tasks-review", mine(), tall, run);
    shot_at(dir, "76g-tasks-review-there", with(offered), tall, run);
    shot_at(dir, "76h-tasks-under-way", with(under_way), tall, |_| {});
    let proposal = super::proposed::settled;
    shot_at(dir, "76i-tasks-proposed", with(proposed), tall, proposal);
}
