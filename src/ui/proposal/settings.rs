//! The parts of Settings about proposed commands and sounds: whether paired
//! computers may propose commands, and whether the app makes any sound.

use super::super::{tick_mark, widgets};
use crate::core::Action;
use crate::model::{InstanceSettings, Sounds, TakeProposals};
use egui::Ui;

/// What the two are set to in the Settings being edited.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Choices {
    pub take: bool,
    pub muted: bool,
}

impl Choices {
    pub fn of(me: &InstanceSettings) -> Choices {
        Choices {
            take: me.proposals == TakeProposals::On,
            muted: me.sounds == Sounds::Muted,
        }
    }

    /// What saving them asks for: nothing for one left as it was.
    pub fn actions(self, me: &InstanceSettings) -> impl Iterator<Item = Action> {
        let was = Choices::of(me);
        let take = (self.take != was.take).then_some(Action::SetTakeProposals(self.take));
        let sounds = (self.muted != was.muted).then_some(Action::SetSounds(!self.muted));
        take.into_iter().chain(sounds)
    }
}

pub(in crate::ui) fn section(ui: &mut Ui, c: &mut Choices) {
    ui.add_space(16.0);
    widgets::section(ui, "Proposed commands");
    tick_mark::checkbox(ui, &mut c.take, "Let paired computers propose commands");
    widgets::small_muted(
        ui,
        match c.take {
            true => {
                "A program on a paired computer can propose new commands, changes to command \
                 groups, or edits and deletions of commands you offer it. Nothing changes until \
                 you accept. To arrange groups, it can list the names and groups of all commands \
                 in projects that both computers have or that it may push or pull, including \
                 commands it can't run. It doesn't see their scripts, descriptions or who may run \
                 them."
            }
            false => {
                "Proposals are turned away, those waiting too, and the program that sends one \
                 is told that this is off. Paired computers can't list your command groups \
                 either."
            }
        },
    );
    ui.add_space(16.0);
    widgets::section(ui, "Sounds");
    tick_mark::checkbox(ui, &mut c.muted, "Mute all sounds");
    widgets::small_muted(
        ui,
        match c.muted {
            false => "A short chime plays when a paired computer proposes commands.",
            true => "The app makes no sound at all.",
        },
    );
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
