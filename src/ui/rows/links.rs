//! Links side by side of which some come and go, such as Stop in the row of
//! a command. egui counts what was drawn before a control into its id, so
//! by its place in the row the keyboard would move from one link to its
//! neighbour: from History to Stop, where a run that another computer
//! starts brings that, and whoever then presses Enter would stop the run.

use super::command::ROUNDED;
use super::{next_line, room_for};
use crate::ui::{focus, said, widgets};
use egui::{Color32, Id, Pos2, Rect, Response, Ui, UiBuilder, vec2};

pub struct Links<'a> {
    pub ui: &'a mut Ui,
    /// One that had the keyboard is gone, and the next gets it.
    owed: bool,
    pub(super) kept: Kept,
    /// How wide the ones after the words on a run are beside each other, as
    /// far as that is known.
    pub(super) others: f32,
    /// Where those begin, on a line under these words.
    below: Option<Pos2>,
}

/// The room that a row keeps for what a run brings.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Kept {
    pub all: f32,
    /// How much of the row's links it is at their start, with nothing in it.
    pub empty: f32,
    /// How much of it the words on a run have where all are on one line.
    pub words: f32,
}

impl<'a> Links<'a> {
    /// Links drawn in `ui`, which holds each of them once.
    pub fn new(ui: &'a mut Ui) -> Links<'a> {
        Links {
            ui,
            owed: false,
            kept: Kept::default(),
            others: 0.0,
            below: None,
        }
    }

    /// Room for the words on a run, which come first: `wide`, or all of a
    /// line where none has room for all of the links. Returns how much.
    pub fn words(&mut self, wide: f32, there: bool) -> f32 {
        self.kept.words = wide;
        let wide = match self.ui.layout().main_wrap() {
            // Words that are cut short would take the rest from Stop, which
            // then went on to a line of its own.
            true => self.ui.max_rect().width() - ROUNDED,
            false => wide,
        };
        self.keep(wide, there);
        wide
    }

    /// The others follow those words, or end the next line where the words
    /// have one of their own.
    pub fn others(&mut self) {
        if self.ui.layout().main_wrap() {
            next_line(self.ui);
            // All but the least, or rounding may leave the last no room.
            let before = self.ui.max_rect().width() - self.others - 0.5;
            self.ui.add_space(before.max(0.0));
            self.below = Some(self.ui.cursor().left_top());
        }
    }

    /// How wide all of them would be on one line, by what those took that
    /// are on the line below the words.
    pub(super) fn on_one_line(&self) -> Option<f32> {
        let from = self.below?;
        let at = self.ui.cursor().left_top();
        let gap = self.ui.spacing().item_spacing.x;
        let line = self.ui.max_rect();
        let others = match (at.y - from.y).abs() < 1.0 {
            true => at.x - gap - from.x,
            // They had too little of that line, and get all of it.
            false if from.x > line.left() + 0.5 => line.width(),
            false => return None,
        };
        Some(self.kept.words + gap + others)
    }

    /// Room for something `wide` that a command's first run brings, whether
    /// it is `there` or not: nothing moves as it comes.
    pub fn keep(&mut self, wide: f32, there: bool) {
        room_for(self.ui, wide);
        let whole = wide + self.ui.spacing().item_spacing.x;
        self.kept.all += whole;
        if there {
            return;
        }
        let at = self.ui.next_widget_position();
        let room = Rect::from_min_size(at, vec2(wide, 0.0));
        self.ui.advance_cursor_after_rect(room);
        let start = self.ui.max_rect().left() + self.kept.empty;
        if at.x <= start + 0.5 {
            self.kept.empty += whole;
        }
    }

    /// The link that does `verb`, said as `name`, while it is `there`. It
    /// goes by what it does, and leaves the keyboard to the one after it
    /// when it goes.
    pub fn link(
        &mut self,
        there: bool,
        verb: &str,
        name: &str,
        color: Option<Color32>,
    ) -> Option<Response> {
        let own = self.ui.scope_id().with(verb);
        if !there {
            let part = self.ui.new_child(UiBuilder::new().scope_id(own));
            self.owed |= part.memory(|m| m.has_focus(part.next_auto_id()));
            return None;
        }
        // A part of a line that wraps doesn't go on to the next by itself.
        room_for(self.ui, widgets::text_width(self.ui, verb));
        let r = focus::keep_as(self.ui, own, |ui| widgets::quiet(ui, verb, color));
        if std::mem::take(&mut self.owed) {
            r.request_focus();
        }
        Some(said::named(r, name))
    }

    /// Whether the link that does `verb` to the command `of` was pressed.
    pub fn pressed(&mut self, there: bool, verb: &str, of: &str, color: Option<Color32>) -> bool {
        let link = self.link(there, verb, &format!("{verb} {of}"), color);
        link.is_some_and(|r| r.clicked())
    }

    /// Once all are drawn: with none after the one that is gone, the
    /// keyboard goes to `control`.
    pub fn or(self, control: Id) {
        if self.owed {
            self.ui.memory_mut(|m| m.request_focus(control));
        }
    }
}
