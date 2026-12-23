//! The viewer over the sample preview, for the tests of how it scrolls and
//! of what it says of where two copies differ.

use super::{FakeBackend, NoPicker, build, sample_preview};
use egui::{Event, Modifiers, MouseWheelUnit, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::TransferState;
use project_transfer::net::FilePart;
use project_transfer::ui::App;
use project_transfer::viewer::{Copies, FileAsk, FileView, Shown};
use std::path::PathBuf;
use std::sync::Arc;

type H = Harness<'static, App>;

pub const HERE: &str = "README.md here";
pub const THERE: &str = "README.md on Desktop Swift Heron";

fn id(n: u128) -> uuid::Uuid {
    uuid::Uuid::from_u128(n)
}

/// `lines` lines, each `wide` characters or so.
pub fn text(lines: usize, wide: usize) -> Vec<String> {
    let more = "and more ".repeat(wide / 9);
    (1..=lines).map(|n| format!("line {n} {more}")).collect()
}

/// The viewer in a window of `size`, whose line is unticked, as the
/// preview leaves a file that is newer there.
fn open(size: [f32; 2], view: FileView) -> H {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    let mut h = build(fake.clone(), Box::new(NoPicker), size, 1.0, false);
    h.run_ok();
    fake.update(|s| s.file_view = Some(view));
    h
}

fn view(here: &str, there: &str) -> FileView {
    let part = |t: &str| {
        Some(Ok(FilePart {
            size: t.len() as u64,
            mtime_ms: 0,
            bytes: t.as_bytes().to_vec(),
        }))
    };
    FileView {
        ask: FileAsk {
            peer: id(2),
            project: id(10),
            folder: id(20),
            local_root: PathBuf::from("/Users/jdoe/Dev/garden-planner/app"),
            rel: "README.md".into(),
            copies: Copies::Both,
        },
        opened: 1,
        shown: Some(Arc::new(Shown::build(part(here), part(there)))),
    }
}

/// The viewer in a window of `size` over two copies.
pub fn viewing(size: [f32; 2], here: &str, there: &str) -> H {
    open(size, view(here, there))
}

/// The viewer over a file only this computer has.
pub fn viewing_one(size: [f32; 2], here: &str) -> H {
    let mut only = view(here, here);
    only.ask.copies = Copies::Here;
    let mut shown = Shown::clone(only.shown.as_ref().unwrap());
    (shown.there, shown.rows, shown.alike) = (None, Vec::new(), None);
    only.shown = Some(Arc::new(shown));
    open(size, only)
}

/// Copies whose viewer has as much around its panes as there can be: line
/// endings that differ too, and more differences than the sentence names.
pub fn full(lines: usize, wide: usize) -> (String, String) {
    let here = text(lines, wide);
    let mut there = here.clone();
    for n in (5..lines).step_by(9) {
        there[n] = format!("now {n}");
    }
    (here.join("\n"), there.join("\r\n"))
}

/// Copies that differ in the line in the middle.
pub fn plain(lines: usize, wide: usize) -> (String, String) {
    let here = text(lines, wide);
    let mut there = here.clone();
    there[lines / 2] = "changed".into();
    (here.join("\n"), there.join("\n"))
}

/// Where the control or text called `label` is.
pub fn rect(h: &H, label: &str) -> Rect {
    h.get_by_label(label).rect()
}

/// Turns the wheel over `pos` by so many points.
pub fn wheel(h: &mut H, pos: Pos2, x: f32, y: f32) {
    h.input_mut().events.extend([
        Event::PointerMoved(pos),
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(x, y),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        },
    ]);
    h.run_ok();
}
