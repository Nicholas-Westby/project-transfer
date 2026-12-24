//! The parts of Settings about proposed commands and sounds: whether paired
//! computers may propose commands, and which sounds the app makes, if any.

use super::super::{arrows, marks, settings, tick_mark, widgets};
use crate::core::Action;
use crate::model::{AwaySounds, InstanceSettings, Sounds, TakeProposals};
use egui::Ui;

/// What they are set to in the Settings being edited.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Choices {
    pub take: bool,
    pub muted: bool,
    pub away: AwaySounds,
}

impl Choices {
    pub fn of(me: &InstanceSettings) -> Choices {
        Choices {
            take: me.proposals == TakeProposals::On,
            muted: me.sounds == Sounds::Muted,
            away: me.away_sounds,
        }
    }

    /// What saving them asks for: nothing for one left as it was.
    pub fn actions(self, me: &InstanceSettings) -> impl Iterator<Item = Action> {
        let was = Choices::of(me);
        let take = (self.take != was.take).then_some(Action::SetTakeProposals(self.take));
        let sounds = (self.muted != was.muted).then_some(Action::SetSounds(!self.muted));
        let away = (self.away != was.away).then_some(Action::SetAwaySounds(self.away));
        take.into_iter().chain(sounds).chain(away)
    }
}

pub(in crate::ui) fn proposals(ui: &mut Ui, take: &mut bool) {
    settings::section(ui, "Proposed commands");
    let means = match *take {
        true => {
            "A program on a paired computer can propose new commands, changes to command groups, \
             or edits and deletions of commands you offer it. Nothing changes until you accept. \
             To arrange groups, it can list the names and groups of all commands in projects \
             that both computers have or that it may push or pull, including commands it can't \
             run. It doesn't see their scripts, descriptions or who may run them."
        }
        false => {
            "Proposals are turned away, those waiting too, and the program that sends one is \
             told that this is off. Paired computers can't list your command groups either."
        }
    };
    let propose = "Let paired computers propose commands";
    tick_mark::explained(ui, take, propose, means);
}

pub(in crate::ui) fn sounds(ui: &mut Ui, c: &mut Choices) {
    settings::section(ui, "Sounds");
    tick_mark::grouped(ui, |ui| {
        tick_mark::checkbox(ui, &mut c.muted, "Mute all sounds");
        if !c.muted {
            tick_mark::choice_note(
                ui,
                "Notifications, proposed commands, runs to approve and computers that ask to \
                 pair make a sound.",
            );
        }
    });
    if c.muted {
        return;
    }
    ui.add_space(6.0);
    arrows::group(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            widgets::muted(ui, "While you use another window");
            for (level, label) in [
                (AwaySounds::All, "Every sound"),
                (AwaySounds::Urgent, "Urgent only"),
                (AwaySounds::Never, "No sound"),
            ] {
                if marks::choice(ui, c.away == level, label).clicked() {
                    c.away = level;
                }
            }
        })
    });
    widgets::small_muted(
        ui,
        match c.away {
            AwaySounds::All => "Also while this window is minimized or behind others.",
            AwaySounds::Urgent => {
                "Urgent notifications, runs that need your approval and computers that ask to \
                 pair. The rest make a sound only while this window is in front."
            }
            AwaySounds::Never => {
                "Sounds play only while this window is in front. Its icon still asks for \
                 attention when something waits for you."
            }
        },
    );
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
