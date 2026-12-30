//! The foot of the viewer: the box of the file's line, how long lines and
//! large pictures show, and Close. In a narrow window the boxes have a line
//! of their own.

use super::dialogs::{right_row, status_row};
use super::pictures;
use super::preview::Tick;
use super::tips::Tips as _;
use super::{focus, tick_mark, widgets};
use crate::core::Action;
use crate::model::Direction;
use crate::viewer::FileAsk;
use egui::{Id, Ui};

const WRAP: &str = "Wrap lines";
const ACTUAL: &str = "Actual size";
const CLOSE: &str = "Close";
/// The room between two boxes, besides what is between any two controls.
const APART: f32 = 8.0;

/// What a viewer has at its foot.
#[derive(Clone, Copy, Default)]
pub struct Foot {
    /// The box of the file's line, and which way its transfer goes.
    pub include: Option<(Tick, Direction)>,
    /// Whether long lines go on in the next row, where any lines show.
    pub wrap: Option<bool>,
    /// Whether pictures show at their own size, where any show.
    pub actual: Option<bool>,
}

/// What its user asks for in the viewer.
#[derive(Clone, Debug, PartialEq)]
pub enum Asks {
    /// To tick the file, or to untick it.
    Include(bool),
    Wrap(bool),
    /// To show another file of the same list.
    Go(FileAsk),
    Close,
}

impl Asks {
    /// What that asks of the core over the preview that has the file `of`.
    pub fn action(self, of: &FileAsk) -> Action {
        match self {
            Asks::Include(ticked) => Action::Tick {
                project: of.project,
                folder: of.folder,
                rel: of.rel.clone(),
                ticked,
            },
            Asks::Wrap(on) => Action::WrapLines(on),
            Asks::Go(ask) => Action::OpenFile(ask),
            Asks::Close => Action::CloseFile,
        }
    }
}

fn include_words(direction: Direction) -> &'static str {
    match direction {
        Direction::Push => "Include this file in the push",
        Direction::Pull => "Include this file in the pull",
    }
}

impl Foot {
    /// Whether all of it fits on one line.
    fn on_one(&self, ui: &Ui) -> bool {
        let space = ui.spacing();
        let (gap, pad) = (space.item_spacing.x, 2.0 * space.button_padding.x);
        let mark = space.icon_width + space.icon_spacing + gap;
        let text = |words: &str| widgets::text_width(ui, words);
        let include = self.include.map(|(_, way)| mark + text(include_words(way)));
        let wrap = self.wrap.map(|_| mark + text(WRAP));
        let actual = self.actual.map(|_| mark + text(ACTUAL));
        let boxes = [include, wrap, actual].into_iter().flatten();
        let boxes = boxes.reduce(|all, wide| all + APART + wide);
        boxes.unwrap_or_default() + text(CLOSE) + pad <= ui.available_width()
    }

    /// How much taller it is than a sheet's one line of buttons.
    pub fn more(&self, ui: &Ui) -> f32 {
        match self.on_one(ui) {
            true => 0.0,
            false => ui.spacing().interact_size.y + ui.spacing().item_spacing.y,
        }
    }

    pub fn show(&self, ui: &mut Ui) -> Option<Asks> {
        // The same in either form, so that the keyboard stays where it is.
        let id = ui.scope_id().with("the foot of the viewer");
        let one = self.on_one(ui);
        let mut asks = None;
        let boxes = |ui: &mut Ui| asks = self.boxes(ui, id);
        let close = |ui: &mut Ui| {
            let add = |ui: &mut Ui| widgets::primary(ui, CLOSE);
            focus::keep_as(ui, id.with(CLOSE), add).clicked()
        };
        let closes = if one {
            status_row(ui, boxes, close)
        } else {
            ui.horizontal_wrapped(boxes);
            right_row(ui, close).inner
        };
        asks.or(closes.then_some(Asks::Close))
    }

    fn boxes(&self, ui: &mut Ui, id: Id) -> Option<Asks> {
        let include = self.include.and_then(|(tick, way)| {
            let add = |ui: &mut Ui| include_box(ui, tick, include_words(way));
            focus::keep_as(ui, id.with("include"), add)
        });
        let mut before = self.include.is_some();
        let mut own = |ui: &mut Ui, on: Option<bool>, words: &str| {
            let mut on = on?;
            if std::mem::replace(&mut before, true) {
                // Apart, as each is about something else.
                ui.add_space(APART);
            }
            let add = |ui: &mut Ui| tick_mark::checkbox(ui, &mut on, words);
            let r = focus::keep_as(ui, id.with(words), add);
            r.changed().then_some(on)
        };
        let wrap = own(ui, self.wrap, WRAP);
        if let Some(on) = own(ui, self.actual, ACTUAL) {
            pictures::actual::turn(ui, on);
        }
        include.map(Asks::Include).or(wrap.map(Asks::Wrap))
    }
}

/// The file's box, called `words`, as its line has it. Returns true to tick
/// it or false to untick it once changed.
fn include_box(ui: &mut Ui, tick: Tick, words: &str) -> Option<bool> {
    let mut on = tick == Tick::On;
    let ticked = on;
    // `tick_mark::checkbox` has no off state; this fills the box as it does.
    #[allow(clippy::disallowed_methods)]
    let r = tick_mark::filled_if(ui, ticked, |ui| {
        ui.add_enabled(tick != Tick::Under, egui::Checkbox::new(&mut on, words))
    });
    tick_mark::note(ui, &r);
    let r = r.off("The folder it is in is unticked.");
    r.changed().then_some(on)
}
