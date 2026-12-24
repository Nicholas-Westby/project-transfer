//! Links side by side of which some come and go, such as Stop in the row of
//! a command. egui counts what was drawn before a control into its id, so
//! by its place in the row the keyboard would move from one link to its
//! neighbour: from History to Stop, where a run that another computer
//! starts brings that, and whoever then presses Enter would stop the run.

use super::room_for;
use crate::ui::{focus, said, widgets};
use egui::{Color32, Id, Response, Ui, UiBuilder};

pub struct Links<'a> {
    pub ui: &'a mut Ui,
    /// One that had the keyboard is gone, and the next gets it.
    owed: bool,
}

impl<'a> Links<'a> {
    /// Links drawn in `ui`, which holds each of them once.
    pub fn new(ui: &'a mut Ui) -> Links<'a> {
        Links { ui, owed: false }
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
