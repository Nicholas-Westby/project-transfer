//! The viewer over the sample preview, for the tests of how it scrolls and
//! of what it says of where two copies differ.

use super::{FakeBackend, NoPicker, build, sample_preview};
use egui::{Event, Modifiers, MouseWheelUnit, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Action, TransferState};
use project_transfer::model::Direction;
use project_transfer::net::FilePart;
use project_transfer::ui::App;
use project_transfer::viewer::{Copies, FileAsk, FileView, Opener, Shown};
use std::path::PathBuf;
use std::sync::Arc;

pub type H = Harness<'static, App>;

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

/// The preview in a window of `size`, whose line is unticked, as it leaves
/// a file that is newer there.
fn preview(size: [f32; 2]) -> (Arc<FakeBackend>, H) {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    let mut h = build(fake.clone(), Box::new(NoPicker), size, 1.0, false);
    h.run_ok();
    (fake, h)
}

/// Has long lines go on in the next row, as they do unless its user has said
/// otherwise, or each line on one.
fn open(size: [f32; 2], view: FileView, wrap: bool) -> H {
    let (fake, h) = preview(size);
    fake.update(|s| {
        s.me.unwrapped = !wrap;
        s.file_view = Some(view);
    });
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
            opener: Opener::Preview(Direction::Push),
        },
        opened: 1,
        shown: Some(Arc::new(Shown::build(part(here), part(there)))),
    }
}

/// The viewer in a window of `size` over two copies.
pub fn viewing(size: [f32; 2], here: &str, there: &str) -> H {
    open(size, view(here, there), true)
}

/// `viewing` with each line on one row, however long.
pub fn viewing_unwrapped(size: [f32; 2], here: &str, there: &str) -> H {
    open(size, view(here, there), false)
}

/// The viewer over a file only this computer has, with each line on one row
/// or not.
pub fn viewing_one(size: [f32; 2], here: &str, wrap: bool) -> H {
    open(size, one(here), wrap)
}

fn one(here: &str) -> FileView {
    let mut only = view(here, here);
    only.ask.copies = Copies::Here;
    only.shown = only.shown.map(|both| Arc::new(half(&both, false)));
    only
}

/// The copy here alone, `waiting` for the other one or not.
fn half(both: &Shown, waiting: bool) -> Shown {
    Shown {
        there: None,
        rows: Vec::new(),
        within: Vec::new(),
        differences: Vec::new(),
        alike: None,
        compared: None,
        waiting,
        ..both.clone()
    }
}

/// The preview of the viewer that opens in `steps`: what of the two copies
/// has been read, as the core hands it on.
pub struct Reading {
    fake: Arc<FakeBackend>,
    view: FileView,
}

/// The preview, and the viewer over two copies to open in it.
pub fn reading(size: [f32; 2], here: &str, there: &str) -> (Reading, H) {
    let (fake, h) = preview(size);
    let view = view(here, there);
    (Reading { fake, view }, h)
}

/// `reading` over the copies in `both` of the file `rel`.
pub fn reading_of(size: [f32; 2], rel: &str, both: Shown) -> (Reading, H) {
    let (mut reading, h) = reading(size, "", "");
    reading.view.ask.rel = rel.into();
    reading.view.shown = Some(Arc::new(both));
    (reading, h)
}

impl Reading {
    fn show(&self, shown: Option<Shown>) {
        let mut view = self.view.clone();
        view.shown = shown.map(Arc::new);
        self.fake.update(|s| s.file_view = Some(view));
    }

    /// Neither copy has been read yet.
    pub fn opens(&self) {
        self.show(None);
    }

    /// The copy here has.
    pub fn here(&self) {
        let both = self.view.shown.as_ref().unwrap();
        self.show(Some(half(both, true)));
    }

    /// Both have.
    pub fn both(&self) {
        self.show(self.view.shown.as_deref().cloned());
    }

    /// The viewer is closed, and `rel` is the next file to open: two copies
    /// of it, `here` and `there`.
    pub fn next(&mut self, rel: &str, here: &str, there: &str) {
        let both = view(here, there).shown.unwrap();
        self.next_of(rel, (*both).clone());
    }

    /// `next` with the copies in `both`.
    pub fn next_of(&mut self, rel: &str, both: Shown) {
        self.fake.update(|s| s.file_view = None);
        self.view.opened += 1;
        self.view.ask.rel = rel.into();
        self.view.shown = Some(Arc::new(both));
    }

    /// Long lines go on in the next row, or each is on one.
    pub fn wraps(&self, wrap: bool) {
        self.fake.update(|s| s.me.unwrapped = !wrap);
    }

    /// What the window has asked the core for.
    pub fn asked(&self) -> Vec<Action> {
        self.fake.actions()
    }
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

/// Where the copy called `name`, `HERE` or `THERE`, is. One whose lines
/// all show is no stop for the keyboard and so has no name: it is then half
/// of what is between the buttons and the sheet's foot.
pub fn pane(h: &H, name: &str) -> Rect {
    if let Some(pane) = h.query_by_label(name) {
        return pane.rect();
    }
    let (left, close) = (rect(h, "Include this file in the push"), rect(h, "Close"));
    let top = rect(h, "Next difference").bottom();
    let all = Rect::from_min_max(pos2(left.left(), top), pos2(close.right(), close.top()));
    let half = (all.width() - 8.0) / 2.0;
    match name {
        HERE => all.with_max_x(all.left() + half),
        _ => all.with_min_x(all.right() - half),
    }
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
