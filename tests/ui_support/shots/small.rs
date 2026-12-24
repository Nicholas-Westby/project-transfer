//! Small windows, and the usual one zoomed: layout is in points, so the
//! window at 150 percent lays out as one of 733x480, at 200 percent as one
//! of 550x360, and the smallest window at 200 percent as one of 450x300.

use super::super::sample_preview;
use super::{FakeBackend, shot_at};
use egui_kittest::kittest::Queryable;
use project_transfer::core::TransferState;
use project_transfer::model::TextSize;
use std::path::Path;

pub(super) const SIZES: [(&str, [f32; 2]); 3] = [
    ("733x480", [733.0, 480.0]),
    ("550x360", [550.0, 360.0]),
    ("450x300", [450.0, 300.0]),
];

pub fn all(dir: &Path) {
    for (tag, size) in SIZES {
        shot_at(
            dir,
            &format!("60-main-{tag}"),
            FakeBackend::seeded(),
            size,
            |_| {},
        );
        let f = FakeBackend::seeded();
        f.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
        shot_at(dir, &format!("61-preview-{tag}"), f, size, |_| {});
        shot_at(
            dir,
            &format!("62-settings-{tag}"),
            FakeBackend::seeded(),
            size,
            |h| {
                h.get_by_label("Settings").click_accesskit();
            },
        );
    }
    let f = FakeBackend::seeded();
    f.update(|s| {
        let mut p = sample_preview(s);
        for i in 0..3 {
            let mut f = p.folders[1].clone();
            f.name = format!("data-{i}");
            p.folders.push(f);
        }
        s.transfer = TransferState::Ready(p);
    });
    shot_at(dir, "63-preview-five-folders", f, super::SIZE, |_| {});
    // The text size the settings keep: the usual window at 150 percent.
    let f = FakeBackend::seeded();
    f.update(|s| s.me.text_size = TextSize(150));
    shot_at(dir, "66-main-text-150", f, super::SIZE, |_| {});
    // The end of a command's output in the smallest window at 150 percent,
    // with the output just copied.
    let f = FakeBackend::seeded();
    shot_at(dir, "67-output-600x400", f, [600.0, 400.0], |h| {
        let copy = h.get_by_label("Copy output of Install git hooks");
        copy.scroll_to_me();
        copy.click_accesskit();
    });
    let size = [550.0, 360.0];
    shot_at(dir, "64-help-550x360", FakeBackend::seeded(), size, |h| {
        h.get_by_label("Help").click_accesskit();
    });
    shot_at(
        dir,
        "65-add-command-550x360",
        FakeBackend::seeded(),
        size,
        |h| {
            h.get_by_label("Add command").click_accesskit();
        },
    );
}
