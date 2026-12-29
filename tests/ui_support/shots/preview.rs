//! A transfer's preview: its lists, the pointer and the keyboard on a
//! line, and the dialog that ignores files.

use super::super::a11y::line;
use super::super::preview::{in_other_case, in_other_spelling, only_skipped};
use super::super::sample_preview;
use super::{FakeBackend, shot};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Stopped, TransferState};
use project_transfer::model::ThemeChoice;
use project_transfer::net::NotApproved;
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;

pub fn all(dir: &Path) {
    let none = |_: &mut Harness<'static, App>| {};
    let f = FakeBackend::seeded();
    f.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    shot(dir, "04-preview", f, none);
    let f = FakeBackend::seeded();
    f.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    let lf = f.clone();
    lf.update(|s| s.me.theme = ThemeChoice::Light);
    shot(dir, "04b-preview-light", lf, none);

    let f = FakeBackend::seeded();
    f.update(|s| {
        let mut p = sample_preview(s);
        p.folders.iter_mut().for_each(|f| f.plan.changes.clear());
        p.description = true;
        s.transfer = TransferState::Ready(p);
    });
    shot(dir, "04c-preview-description-only", f, none);
    let f = FakeBackend::seeded();
    f.update(|s| {
        let mut p = sample_preview(s);
        only_skipped(&mut p);
        s.transfer = TransferState::Ready(p);
    });
    shot(dir, "04l-preview-only-skipped", f, none);
    let f = FakeBackend::seeded();
    f.update(|s| {
        let mut p = sample_preview(s);
        in_other_case(&mut p);
        s.transfer = TransferState::Ready(p);
    });
    shot(dir, "04m-preview-other-case", f, |h| {
        line(h, "docs/Soil.md").scroll_to_me();
    });
    let f = FakeBackend::seeded();
    f.update(|s| {
        let mut p = sample_preview(s);
        in_other_spelling(&mut p);
        s.transfer = TransferState::Ready(p);
    });
    shot(dir, "04n-preview-other-spelling", f, |h| {
        line(h, "docs/Caf\u{e9}.md").scroll_to_me();
    });
    shot(
        dir,
        "04d-preview-ignore-hover",
        with_drawings(ThemeChoice::Dark),
        |h| {
            line(h, "exports/2026/plot-01.svg").scroll_to_me();
            h.run_ok();
            line(h, "exports/2026/plot-01.svg").hover();
        },
    );
    for (name, theme) in [
        ("04e-ignore-dialog", ThemeChoice::Dark),
        ("04f-ignore-dialog-light", ThemeChoice::Light),
    ] {
        shot(dir, name, with_drawings(theme), |h| {
            line(h, "exports/2026/plot-01.svg").scroll_to_me();
            h.run_ok();
            line(h, "exports/2026/plot-01.svg").hover();
            h.run_ok();
            h.get_by_label("Ignore exports/2026/plot-01.svg in app…")
                .click();
            h.run_ok();
            h.get_by_label("Everything in exports").click();
        });
    }
    shot(
        dir,
        "04g-ignore-dialog-blank",
        with_drawings(ThemeChoice::Dark),
        |h| {
            h.get_by_label("Ignore files…").click();
        },
    );
    let f = FakeBackend::seeded();
    f.update(|s| {
        let mut p = sample_preview(s);
        p.request.only_chosen = true;
        p.description = false;
        for f in &mut p.folders {
            f.untick_all();
            f.tick("README.md");
        }
        s.transfer = TransferState::Ready(p);
    });
    shot(dir, "04k-choose-files", f, |_| {});
    let f = FakeBackend::seeded();
    f.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    shot(dir, "04h-preview-keyboard-on-a-line", f, |h| {
        h.get_by_role_and_label(Role::List, "Changed").focus();
        h.run_ok();
        h.key_press(egui::Key::ArrowDown);
    });
    let f = FakeBackend::seeded();
    f.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    let denied = f.clone();
    shot(dir, "04i-not-approved", f, |_| {
        let how = Stopped::of(&NotApproved::Denied.into(), false);
        denied.update(|s| s.transfer = TransferState::Failed(how));
    });
}

/// The sample preview with drawings to ignore, in `theme`.
fn with_drawings(theme: ThemeChoice) -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.me.theme = theme;
        super::super::with_drawings(s);
    });
    f
}
