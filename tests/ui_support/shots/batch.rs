//! Batches: ticking projects in the list, and the sheet from comparing
//! them to each one's result.

use super::super::a11y::line;
use super::super::batch::{finished_batch, push_batch, sync_batch};
use super::super::preview::only_skipped;
use super::{FakeBackend, shot};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{BatchStep, ItemState, TransferState, Underway};
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Ticks garden-planner and seed-catalog.
fn tick_two(h: &mut Harness<'static, App>) {
    h.get_by_label("Select").click_accesskit();
    h.run_ok();
    h.get_by_label("garden-planner").click_accesskit();
    h.run_ok();
    h.get_by_label("seed-catalog").click_accesskit();
}

pub fn all(dir: &Path) {
    shot(dir, "30-select", FakeBackend::seeded(), |h| {
        h.get_by_label("Select").click_accesskit();
    });
    shot(dir, "30b-select-two", FakeBackend::seeded(), tick_two);
    let light = FakeBackend::seeded();
    light.update(|s| s.me.theme = ThemeChoice::Light);
    shot(dir, "30c-select-two-light", light, tick_two);

    let f = FakeBackend::seeded();
    f.update(|s| {
        let mut b = sync_batch(s);
        b.step = BatchStep::Comparing;
        b.items[0].state = ItemState::Comparing;
        for i in &mut b.items[1..] {
            i.state = ItemState::Waiting;
            i.preview = None;
        }
        b.items[0].preview = None;
        s.transfer = TransferState::Batch(b);
    });
    shot(dir, "31-comparing", f, |_| {});

    let f = FakeBackend::seeded();
    f.update(|s| s.transfer = TransferState::Batch(push_batch(s)));
    shot(dir, "32-preview-push", f, |_| {});
    let f = FakeBackend::seeded();
    f.update(|s| {
        let mut b = push_batch(s);
        for i in &mut b.items {
            only_skipped(Arc::make_mut(i.preview.as_mut().expect("compared")));
        }
        s.transfer = TransferState::Batch(b);
    });
    shot(dir, "32g-preview-only-skipped", f, |_| {});
    let f = FakeBackend::seeded();
    f.update(|s| s.transfer = TransferState::Batch(push_batch(s)));
    shot(dir, "32b-preview-push-folded", f, |h| {
        let changes = h.get_all_by_label_contains("Changes in ").next();
        changes.unwrap().click_accesskit();
    });
    let f = FakeBackend::seeded();
    f.update(|s| s.transfer = TransferState::Batch(sync_batch(s)));
    shot(dir, "32c-preview-sync", f, |_| {});
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.me.theme = ThemeChoice::Light;
        s.transfer = TransferState::Batch(sync_batch(s));
    });
    shot(dir, "32d-preview-sync-light", f, |_| {});
    let f = FakeBackend::seeded();
    f.update(|s| s.transfer = TransferState::Batch(sync_batch(s)));
    shot(dir, "32e-ignore-dialog", f, |h| {
        line(h, "todo.txt").scroll_to_me();
        h.run_ok();
        line(h, "todo.txt").hover();
        h.run_ok();
        h.get_by_label("Ignore todo.txt in app of garden-planner…")
            .click();
    });
    let f = FakeBackend::seeded();
    f.update(|s| s.transfer = TransferState::Batch(sync_batch(s)));
    shot(dir, "32f-ignore-typed", f, |h| {
        h.get_by_label("Ignore files…").click_accesskit();
        h.run_ok();
        let field = h.get_by_role_and_label(Role::TextInput, "Pattern");
        field.focus();
        field.type_text("*.csv");
    });

    let f = FakeBackend::seeded();
    f.update(|s| {
        let mut b = sync_batch(s);
        b.items[0].state = ItemState::Done(Default::default());
        b.items[2].state = ItemState::Running;
        b.step = BatchStep::Running(Underway {
            done: 4_200_000,
            total: 9_800_000,
            files: 45,
            current: "src/main.rs".into(),
            // A Windows clock counts from boot, so it may not reach back that far.
            started: Instant::now()
                .checked_sub(Duration::from_secs(74))
                .unwrap_or_else(Instant::now),
            left: Some(Duration::from_secs(95)),
        });
        s.transfer = TransferState::Batch(b);
    });
    shot(dir, "33-running", f, |_| {});

    let f = FakeBackend::seeded();
    f.update(|s| s.transfer = TransferState::Batch(finished_batch(s)));
    shot(dir, "34-finished", f, |_| {});
}
