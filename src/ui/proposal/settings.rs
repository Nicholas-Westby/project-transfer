//! The parts of Settings about proposed commands and sounds: whether paired
//! computers may propose commands, and which sounds the app makes, if any.

use super::super::{arrows, marks, said, settings, tick_mark, widgets};
use crate::core::Action;
use crate::model::{AwaySounds, InstanceSettings, Sounds, TakeProposals};
use crate::proposals::{MAX_PREFERENCES_CHARS, tidy_preferences};
use egui::{TextEdit, Ui};

/// What they are set to in the Settings being edited.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choices {
    pub take: bool,
    /// How its user likes proposed commands to be made.
    pub prefers: String,
    pub muted: bool,
    pub away: AwaySounds,
}

impl Choices {
    pub fn of(me: &InstanceSettings) -> Choices {
        Choices {
            take: me.proposals == TakeProposals::On,
            prefers: me.proposal_preferences.clone(),
            muted: me.sounds == Sounds::Muted,
            away: me.away_sounds,
        }
    }

    /// What saving them asks for: nothing for one left as it was.
    pub fn actions(&self, me: &InstanceSettings) -> impl Iterator<Item = Action> {
        let was = Choices::of(me);
        let take = (self.take != was.take).then_some(Action::SetTakeProposals(self.take));
        let prefers = tidy_preferences(&self.prefers);
        let prefers = (prefers != was.prefers).then_some(Action::SetProposalPreferences(prefers));
        let sounds = (self.muted != was.muted).then_some(Action::SetSounds(!self.muted));
        let away = (self.away != was.away).then_some(Action::SetAwaySounds(self.away));
        take.into_iter().chain(prefers).chain(sounds).chain(away)
    }
}

/// What the box for how its user likes proposed commands is called.
const PREFERS: &str = "How you like proposed commands";
const EXAMPLE: &str = "Give commands clear names that say whether they only read or also change \
                       things, and put them in groups that make sense. No Python.";

pub(in crate::ui) fn proposals(ui: &mut Ui, c: &mut Choices) {
    settings::section(ui, "Proposed commands");
    let means = match c.take {
        true => {
            "A program on a paired computer can propose projects, commands, changes to command groups \
             and ignore rules, or edits and deletions of commands you offer it. Nothing changes \
             until you accept. For that, it can list the ignore rules and the names and groups \
             of all commands in projects that both computers have or that it may push or pull, \
             including commands it can't run. It doesn't see their scripts, descriptions or who \
             may run them."
        }
        false => {
            "Proposals are turned away, those waiting too, and the program that sends one is \
             told that this is off. Paired computers can't list your command groups or ignore \
             rules either."
        }
    };
    let propose = "Let paired computers propose commands";
    tick_mark::explained(ui, &mut c.take, propose, means);
    if !c.take {
        return;
    }
    widgets::next_label(ui, PREFERS);
    let edit = TextEdit::multiline(&mut c.prefers)
        .hint_text(widgets::hint(EXAMPLE))
        .char_limit(MAX_PREFERENCES_CHARS)
        .desired_rows(3)
        .desired_width(f32::INFINITY);
    let r = widgets::field(ui, edit);
    said::field(ui, &r, PREFERS);
    widgets::small_muted(
        ui,
        "Programs on paired computers read this before they propose, and are asked to follow \
         it. You still review what they propose.",
    );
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
