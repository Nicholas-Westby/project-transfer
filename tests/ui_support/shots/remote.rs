//! Remote commands, on the computer that asks and the one that keeps
//! them, and Help with the control API.

use super::{FakeBackend, FixedPicker, shot};
use crate::ui_support::SMALLEST;
use crate::ui_support::remote::{DEPS, DESKTOP, LAPTOP, TOKEN, kept_for, offered, token_run};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{CommandRun, ControlState, RunStatus};
use project_transfer::model::{ControlApi, ThemeChoice};
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;

const WITH_INPUT: &str = "./scripts/token.sh \"$INPUT_ENVIRONMENT\"";

fn asking(line: &str) -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(|s| offered(s, line));
    f
}

type Window = Harness<'static, App>;

/// `shot` in a window tall enough to show a project's commands.
fn tall(dir: &Path, name: &str, fake: Arc<FakeBackend>, setup: impl FnOnce(&mut Window)) {
    let size = [1100.0, 1040.0];
    let mut h = crate::ui_support::build(fake, Box::new(FixedPicker), size, 2.0, true);
    h.run_ok();
    setup(&mut h);
    h.run_ok();
    let img = h.render().expect("render");
    img.save(dir.join(format!("{name}.png"))).expect("save png");
}

pub fn all(dir: &Path) {
    let none = |_: &mut Window| {};
    let f = asking(WITH_INPUT);
    f.update(|s| {
        let lines = ["Signed in as jdoe.", "tok_live_51H8…x2Qd"];
        token_run(s, &lines, RunStatus::Exited(Some(0)));
    });
    tall(dir, "40-remote-rows", f.clone(), none);
    let light = asking(WITH_INPUT);
    light.update(|s| {
        s.me.theme = ThemeChoice::Light;
        token_run(s, &["Signed in as jdoe."], RunStatus::Running);
    });
    tall(dir, "40b-remote-rows-running-light", light, none);
    shot(dir, "40c-remote-list", f.clone(), |h| {
        h.get_by_label("2 remote commands").click_accesskit();
    });
    shot(dir, "40d-remote-run-inputs", asking(WITH_INPUT), |h| {
        h.get_by_label("▶ API token").click_accesskit();
    });
    let off = asking(WITH_INPUT);
    off.update(|s| s.peers[0].online = false);
    tall(dir, "40e-remote-offline", off.clone(), |h| {
        h.get_by_label("▶ API token").hover();
    });
    // The bar at its most crowded: the smallest window, a long status.
    let mut h = crate::ui_support::build(off, Box::new(FixedPicker), SMALLEST, 2.0, true);
    h.run_ok();
    let img = h.render().expect("render");
    img.save(dir.join("40f-remote-smallest.png")).expect("save");
    tall(dir, "40g-remote-badge-hover", asking("./token.sh"), |h| {
        h.get_by_label("Runs on Desktop Swift Heron").hover();
    });
    // Asked for, and an earlier run of it is still under way there.
    let waiting = asking("./token.sh");
    waiting.update(|s| {
        token_run(s, &[], RunStatus::Running);
        s.remote_runs.get_mut(&(DESKTOP, TOKEN)).unwrap().waiting = true;
    });
    tall(dir, "40h-remote-waiting", waiting, none);

    let host = || {
        let f = FakeBackend::seeded();
        f.update(|s| kept_for(s, &[LAPTOP]));
        f
    };
    shot(dir, "41-remote-runs-editor", host(), |h| {
        h.get_all_by_label("Edit").nth(1).unwrap().click_accesskit();
    });
    shot(dir, "41b-remote-runs-add", FakeBackend::seeded(), |h| {
        h.get_by_label("Add command").click_accesskit();
        h.run_ok();
        h.get_by_label("Share with other projects")
            .click_accesskit();
    });
    let asked = host();
    asked.update(|s| {
        let run = CommandRun {
            lines: Vec::new(),
            status: RunStatus::Exited(Some(0)),
            asked_by: Some("Laptop Quiet Finch".into()),
            waiting: false,
        };
        s.command_runs.insert(DEPS, run);
    });
    tall(dir, "41c-kept-row", asked, |h| {
        h.get_by_label("Runs for Laptop Quiet Finch").hover();
    });
    let both = FakeBackend::seeded();
    both.update(|s| kept_for(s, &[DESKTOP, LAPTOP]));
    tall(dir, "41d-kept-row-two", both.clone(), |h| {
        h.get_by_label("Runs for 2 computers").hover();
    });
    // A computer that may not push needs no caution: here one of each.
    let mixed = host();
    mixed.update(|s| {
        kept_for(s, &[DESKTOP, LAPTOP]);
        s.peers[0].peer.allows.may_push_to_me = false;
    });
    tall(dir, "41e-remote-runs-one-may-push", mixed.clone(), |h| {
        h.get_all_by_label("Edit").nth(1).unwrap().click_accesskit();
    });
    tall(dir, "41f-computers-push-caution", mixed, |h| {
        crate::ui_support::open_computers(h);
    });
    // Kept here with no computer left to run it: it stays until told not to.
    let nobody = || {
        let f = FakeBackend::seeded();
        f.update(|s| kept_for(s, &[]));
        f
    };
    tall(dir, "41g-kept-for-nobody-row", nobody(), |h| {
        h.get_by_label("Stays on this computer").hover();
    });
    tall(dir, "41h-kept-for-nobody-editor", nobody(), |h| {
        h.get_all_by_label("Edit").nth(1).unwrap().click_accesskit();
    });
    tall(dir, "41i-let-it-travel", nobody(), |h| {
        h.get_all_by_label("Edit").nth(1).unwrap().click_accesskit();
        h.run_ok();
        h.get_by_label("Keep it on this computer").click_accesskit();
    });

    shot(dir, "42-help", FakeBackend::seeded(), |h| {
        h.get_by_label("Help").click_accesskit();
    });
    let light = FakeBackend::seeded();
    light.update(|s| s.me.theme = ThemeChoice::Light);
    shot(dir, "42b-help-copied-light", light, |h| {
        h.get_by_label("Help").click_accesskit();
        h.run_ok();
        h.get_by_label("Copy instructions").click_accesskit();
    });
    let turned_off = FakeBackend::seeded();
    turned_off.update(|s| {
        s.me.control_api = ControlApi::Off;
        s.control = ControlState::Off;
    });
    shot(dir, "42c-help-off", turned_off.clone(), |h| {
        h.get_by_label("Help").click_accesskit();
    });
    shot(
        dir,
        "42d-settings-control-api",
        FakeBackend::seeded(),
        |h| {
            h.get_by_label("Help").click_accesskit();
            h.run_ok();
            h.get_by_label("Close").click_accesskit();
            h.run_ok();
            h.get_by_label("Settings").click_accesskit();
            h.run_ok();
            h.get_by_label("Control API").scroll_to_me();
        },
    );
    shot(dir, "42e-settings-from-help", turned_off, |h| {
        h.get_by_label("Help").click_accesskit();
        h.run_ok();
        h.get_by_label("Open Settings").click_accesskit();
    });
    shot(dir, "42f-help-keys", FakeBackend::seeded(), |h| {
        h.get_by_label("Help").click_accesskit();
        h.run_ok();
        h.get_by_label("Keyboard and text size").click_accesskit();
    });
}
