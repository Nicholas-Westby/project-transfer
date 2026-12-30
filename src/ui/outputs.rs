//! Which commands show what their last run printed. That goes by the
//! command and not by the run, so that one that runs again and again, as
//! another computer or a program may have it do, moves nothing in the list
//! it is in: its output stays shown or away, and while it shows it keeps
//! the height it once took.

use super::output_reveal::Panel;
use crate::core::CommandRun;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Outputs {
    /// How this window's user left each: shown or away.
    shown: HashMap<Panel, bool>,
    /// The heights of each that shows.
    tall: HashMap<Panel, Tall>,
    /// The one that was put away by a key: the button for that went with
    /// it, and the words in the row, which show it again, get the keyboard.
    left: Option<Panel>,
}

/// Heights within an output that shows.
#[derive(Clone, Copy, Default)]
struct Tall {
    /// The most all of it came to.
    all: f32,
    /// What is under the lines, without a field for replies and with one.
    under: [Option<f32>; 2],
}

impl Outputs {
    /// Whether the output of `run` shows, the last run of the command at
    /// `panel`. Before the command showed any, or anyone put it away, only
    /// a run that this window's user asked for does.
    pub fn shows(&self, panel: Panel, run: &CommandRun) -> bool {
        let asked_here = run.asked_by.is_none() && !run.by_program;
        self.shown.get(&panel).copied().unwrap_or(asked_here)
    }

    pub fn show(&mut self, panel: Panel, shown: bool) {
        self.shown.insert(panel, shown);
        if !shown {
            self.tall.remove(&panel);
        }
    }

    /// Puts the output at `panel` away by a button in it, which had the
    /// keyboard or not.
    pub fn put_away(&mut self, panel: Panel, keyboard: bool) {
        self.show(panel, false);
        self.left = keyboard.then_some(panel);
    }

    /// Whether the words on the run at `panel` get the keyboard now.
    pub fn keyboard_comes(&mut self, panel: Panel) -> bool {
        self.left.take_if(|left| *left == panel).is_some()
    }

    /// How tall the lines of an output have to be for all of it to stay as
    /// tall as it was, at most `most`. `replies` says whether a field for
    /// replies is under them now.
    pub fn least(&self, panel: Panel, replies: bool, most: f32) -> f32 {
        let Some(tall) = self.tall.get(&panel) else {
            return 0.0;
        };
        let known = tall.under[usize::from(replies)];
        let under = known.or(tall.under[usize::from(!replies)]);
        (tall.all - under.unwrap_or_default()).clamp(0.0, most)
    }

    /// How tall the lines and what is under them came out, now that they
    /// show.
    pub fn came_to(&mut self, panel: Panel, replies: bool, lines: f32, under: f32, most: f32) {
        // Whoever asks for the next run.
        self.shown.insert(panel, true);
        let tall = self.tall.entry(panel).or_default();
        tall.under[usize::from(replies)] = Some(under);
        // A lower window has room for less.
        tall.all = tall.all.max(lines + under).min(most + under);
    }
}

#[cfg(test)]
#[path = "outputs_tests.rs"]
mod tests;
