//! Pull files, the built-in command: on the computer that keeps a
//! project's files, and on the one ticked to pull them.

use super::FakeBackend;
use crate::ui_support::remote::{DESKTOP, LAPTOP, OPS, lets_pull, pull_offer, pull_offered};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::TransferState;
use project_transfer::model::{Direction, ThemeChoice};
use project_transfer::transfer::TransferRequest;
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

type Window = Harness<'static, App>;

/// A window tall enough to show a project's commands.
fn tall(dir: &Path, name: &str, fake: Arc<FakeBackend>, setup: impl FnOnce(&mut Window)) {
    if super::skipped(name) {
        return;
    }
    let mut h = super::window(fake, [1100.0, 1040.0]);
    h.run_ok();
    setup(&mut h);
    h.run_ok();
    super::finish(dir, name, &mut h);
}

fn host(computers: &[uuid::Uuid]) -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(|s| lets_pull(s, computers));
    f
}

fn asking() -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(pull_offered);
    f
}

fn add_built_in(h: &mut Window) {
    h.get_by_label("Add command").click_accesskit();
    h.run_ok();
    h.get_by_label("Built-in commands").click_accesskit();
    h.run_ok();
}

pub fn all(dir: &Path) {
    let none = |_: &mut Window| {};
    tall(dir, "43-transfer-status", FakeBackend::seeded(), |h| {
        add_built_in(h);
        h.get_by_label("Transfer status").click_accesskit();
        h.run_ok();
        h.get_by_label("Desktop Swift Heron").click_accesskit();
    });
    tall(dir, "43-push-add", FakeBackend::seeded(), |h| {
        add_built_in(h);
        h.get_by_label("Push files").click_accesskit();
        h.run_ok();
        h.get_by_label("Desktop Swift Heron").click_accesskit();
    });
    tall(dir, "43-pull-add", FakeBackend::seeded(), add_built_in);
    tall(dir, "43b-pull-add-ticked", FakeBackend::seeded(), |h| {
        add_built_in(h);
        h.get_by_label("Desktop Swift Heron").click_accesskit();
    });
    tall(dir, "43c-pull-add-has-it", host(&[DESKTOP]), add_built_in);
    tall(dir, "43d-pull-row", host(&[DESKTOP]), |h| {
        h.get_by_label("Built in, Pull files").hover();
    });
    let light = host(&[DESKTOP, LAPTOP]);
    light.update(|s| s.me.theme = ThemeChoice::Light);
    tall(dir, "43e-pull-row-two-light", light, |h| {
        h.get_by_label("Built in, Pull files").hover();
    });
    tall(dir, "43f-pull-row-nobody", host(&[]), none);
    tall(dir, "43g-pull-edit", host(&[DESKTOP]), |h| {
        h.get_by_label("Edit Pull files").click_accesskit();
    });
    tall(dir, "43h-pull-delete", host(&[DESKTOP]), |h| {
        h.get_by_label("Delete Pull files").click_accesskit();
    });

    tall(dir, "44-offer-row", asking(), |h| {
        h.get_by_label("Built in, Pull files on Desktop Swift Heron")
            .hover();
    });
    let light = asking();
    light.update(|s| s.me.theme = ThemeChoice::Light);
    tall(dir, "44b-offer-row-light", light, none);
    let away = asking();
    away.update(|s| s.peers[0].online = false);
    tall(dir, "44c-offer-row-offline", away, |h| {
        h.get_by_label("Run Pull files").hover();
    });
    let newer = asking();
    newer.update(|s| {
        let p = &s.projects[0];
        let c = pull_offer(p.id, &p.name, "future_files");
        s.remote_commands.insert(DESKTOP, vec![c]);
    });
    tall(dir, "44d-offer-row-newer", newer, none);
    let elsewhere = asking();
    elsewhere.update(|s| {
        let list = s.remote_commands.get_mut(&DESKTOP).unwrap();
        list.push(pull_offer(OPS, "ops", "pull_files"));
    });
    tall(dir, "44e-offer-list", elsewhere, |h| {
        h.get_by_label("2 remote commands").click_accesskit();
    });
    let pull = |s: &project_transfer::core::UiState| TransferRequest {
        peer: DESKTOP,
        project: s.projects[0].id,
        direction: Direction::Pull,
        send_everything: false,
        only_chosen: false,
    };
    let comparing = asking();
    comparing.update(|s| {
        s.by_program = Some(pull(s));
        s.transfer = TransferState::Preparing;
    });
    tall(dir, "45-by-program-comparing", comparing, none);
    let running = asking();
    running.update(|s| {
        s.by_program = Some(pull(s));
        s.transfer = TransferState::Running {
            done: 4_200_000,
            total: 9_000_000,
            files: 128,
            current: "data/fetched/2026-12-09.csv".into(),
            started: Instant::now(),
            left: None,
        };
    });
    tall(dir, "45b-by-program-running", running, none);
    let select = |h: &mut Window, names: &[&str]| {
        h.get_by_label("Select").click_accesskit();
        h.run_ok();
        for name in names {
            h.get_by_label(name).click_accesskit();
            h.run_ok();
        }
    };
    tall(dir, "46-several-with-it", asking(), |h| {
        select(h, &["garden-planner"])
    });
    tall(dir, "46b-several-one-without", asking(), |h| {
        select(h, &["garden-planner", "seed-catalog"])
    });
}
