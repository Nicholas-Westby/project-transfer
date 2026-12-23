//! The built-in commands that go between two computers, wherever they
//! show: each says which two, and which way files go.

use super::{FakeBackend, shot, shot_at};
use crate::ui_support::built_in::{kept_for, offered};
use crate::ui_support::proposals;
use crate::ui_support::remote::{DESKTOP, LAPTOP};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Approval, PastRun, UiState};
use project_transfer::model::{CommandView, ThemeChoice, groups::Row};
use project_transfer::proposals::What;
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;

type Window = Harness<'static, App>;

/// Tall enough to show a project's commands.
const TALL: [f32; 2] = [1100.0, 1300.0];
const NARROW: [f32; 2] = [560.0, 1300.0];

fn with(set: impl FnOnce(&mut UiState)) -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(set);
    f
}

/// Kept here and offered here, which a project can have at once.
fn both_ways(s: &mut UiState) {
    kept_for(s, &[DESKTOP, LAPTOP], false);
    offered(s);
}

fn open(name: &'static str) -> impl FnOnce(&mut Window) {
    move |h| {
        h.get_by_label(name).click_accesskit();
        h.run_ok();
    }
}

pub fn all(dir: &Path) {
    let none = |_: &mut Window| {};
    let gated = with(|s| kept_for(s, &[DESKTOP, LAPTOP], true));
    shot_at(dir, "48-between-kept-gated", gated, TALL, none);
    let light = with(|s| {
        both_ways(s);
        s.me.theme = ThemeChoice::Light;
    });
    shot_at(dir, "48b-between-both-light", light, TALL, none);
    let narrow = |h: &mut Window| h.get_by_label("Edit Transfer status").scroll_to_me();
    shot_at(dir, "48c-between-narrow", with(both_ways), NARROW, narrow);
    let compact = |s: &mut UiState| {
        both_ways(s);
        s.me.command_view = CommandView::Compact;
    };
    shot_at(dir, "48d-between-compact", with(compact), TALL, none);
    shot_at(
        dir,
        "48e-between-compact-narrow",
        with(compact),
        NARROW,
        none,
    );
    let list = || open("4 remote commands");
    shot(dir, "48f-between-list", with(offered), list());
    let short = with(|s| {
        offered(s);
        s.me.command_view = CommandView::Compact;
    });
    shot(dir, "48g-between-list-compact", short, list());
    shot(
        dir,
        "48h-between-organize",
        with(both_ways),
        open("Organize"),
    );
    let asked = with(|s| {
        kept_for(s, &[DESKTOP], true);
        let p = &s.projects[0];
        let c = p.commands.iter().find(|c| c.label == "Push files").unwrap();
        let ask = Approval::new(DESKTOP, "Desktop Swift Heron", p, c);
        s.approvals.push(ask.into());
    });
    shot(dir, "48i-between-approval", asked, none);
    let proposed = with(|s| {
        let item = proposals::waits(What::PullFiles, "So the build has the newest files.");
        let id = uuid::Uuid::from_u128(901);
        s.proposals.push(proposals::proposal(id, vec![item]));
    });
    shot(dir, "48j-between-proposal", proposed, none);
    let ran = with(|s| {
        kept_for(s, &[DESKTOP], false);
        let p = &s.projects[0];
        let c = p.commands.iter().find(|c| c.label == "Compare project");
        let by = "Requested by Desktop Swift Heron".into();
        let run = PastRun::new(p.id, Row::Here(c.unwrap().id), by);
        s.history.start(run);
    });
    shot(
        dir,
        "48k-between-history",
        ran,
        open("History of Compare project"),
    );
}
