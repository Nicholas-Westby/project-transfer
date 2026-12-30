//! The history of a command whose runs got files: a preview of each, once
//! the inputs of a run show.

use crate::ui_support::{FakeBackend, run_files};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::model::{TextSize, ThemeChoice};
use project_transfer::ui::App;
use std::path::Path;

type Window = Harness<'static, App>;

fn click(h: &mut Window, name: &str) {
    h.get_by_label_contains(name).click_accesskit();
    h.run_ok();
}

/// A window with the inputs of the newer run in sight.
fn shot(
    dir: &Path,
    name: &str,
    theme: ThemeChoice,
    (size, text): ([f32; 2], u16),
    then: impl FnOnce(&mut Window),
) {
    if super::skipped(name) {
        return;
    }
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.me.theme = theme;
        s.me.text_size = TextSize(text);
        run_files::history(s);
    });
    let mut h = super::window(fake, size);
    h.run_ok();
    click(&mut h, "History of Install git hooks");
    click(&mut h, "Show inputs for run 2");
    then(&mut h);
    h.run_ok();
    super::finish(dir, name, &mut h);
}

pub fn all(dir: &Path) {
    let usual = ([1100.0, 980.0], 100);
    let small = [900.0, 600.0];
    let dark = ThemeChoice::Dark;
    shot(dir, "16-history-files", dark, usual, |_| {});
    shot(
        dir,
        "16-history-files-light",
        ThemeChoice::Light,
        usual,
        |h| {
            click(h, "View login-error.png");
        },
    );
    shot(dir, "16-history-files-text", dark, usual, |h| {
        click(h, "View release-notes.md");
    });
    shot(dir, "16-history-files-dropped", dark, usual, |h| {
        click(h, "Show inputs for run 1");
    });
    for (name, text) in [
        ("16-history-files-small", 150),
        ("16-history-files-smallest", 200),
    ] {
        shot(dir, name, dark, (small, text), |h| {
            h.get_by_label("View login-error.png for INPUT_SHOTS")
                .scroll_to_me();
        });
    }
}
