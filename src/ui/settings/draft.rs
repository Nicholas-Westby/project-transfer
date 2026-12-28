//! Settings as they are being edited, and the actions that saving them
//! asks for.

use super::super::command_search::Search;
use super::super::types_settings::Types;
use super::super::{control_api, patterns, proposal, recovery};
use super::Section;
use crate::core::Action;
use crate::ignore_rules::ProjectIgnores;
use crate::model::{ControlApi, ControlTransfers, InstanceSettings};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub section: Section,
    /// The tabs shown since Settings opened: each starts at its top.
    pub shown: Vec<Section>,
    /// What is typed in the search: while it is anything, what that finds
    /// on all of the tabs takes the place of the one chosen.
    pub(in crate::ui) search: Box<Search>,
    pub recovery: recovery::Draft,
    pub name: String,
    pub projects_folder: PathBuf,
    pub ignores: patterns::Editor,
    pub always_include: Vec<String>,
    pub removed_defaults: Vec<String>,
    pub new_include: String,
    /// Whether projects are checked for changes, how many minutes apart,
    /// and whether that is every one of the group the list shows.
    pub watch_on: bool,
    pub every_min: u32,
    pub watch_group: bool,
    /// Whether other programs on this computer can use the control API.
    pub control_api: bool,
    /// Whether the control API pushes and pulls projects for them.
    pub control_transfers: bool,
    pub remote_minutes: String,
    /// The types of input made here, and the one being edited.
    pub types: Types,
    /// Scroll to the control API's part once: Help opened Settings for it.
    pub reveal_control_api: bool,
    /// Whether paired computers may propose commands, and sounds are muted.
    pub proposals: proposal::settings::Choices,
    pub notifications: crate::notifications::Preferences,
    pub receive_notes: bool,
    /// Whether the window offers its tours.
    pub tours: bool,
}

impl From<&InstanceSettings> for Draft {
    fn from(s: &InstanceSettings) -> Draft {
        Draft {
            section: Section::General,
            shown: Vec::new(),
            search: Box::default(),
            recovery: s.recovery.into(),
            name: s.name.clone(),
            projects_folder: s.projects_folder.clone(),
            ignores: patterns::Editor {
                list: ProjectIgnores {
                    patterns: s.extra_ignores.clone(),
                    conditional: s.conditional_ignores.clone(),
                },
                ..Default::default()
            },
            always_include: s.always_include.clone(),
            removed_defaults: s.removed_default_ignores.clone(),
            new_include: String::new(),
            watch_on: s.watch.on,
            every_min: s.watch.every_min,
            watch_group: s.watch.shown_group,
            control_api: s.control_api == ControlApi::On,
            control_transfers: s.control_transfers == ControlTransfers::On,
            remote_minutes: s.remote_timeout.minutes().to_string(),
            types: Types::of(&s.input_types),
            reveal_control_api: false,
            proposals: proposal::settings::Choices::of(s),
            notifications: s.notifications,
            receive_notes: !s.block_scratchpad,
            tours: !s.hide_tours,
        }
    }
}

impl Draft {
    /// Settings with `text` in its search.
    pub fn searching(me: &InstanceSettings, text: &str) -> Draft {
        let mut draft = Draft::from(me);
        // No project is behind this search: its field has the nil id.
        draft.search.show(uuid::Uuid::nil(), text.to_string());
        draft
    }

    /// The actions that turn `me` into this draft; nothing for unchanged parts.
    pub fn actions(&self, me: &InstanceSettings) -> Vec<Action> {
        let mut out = Vec::new();
        if let Some(prefs) = self.recovery.value()
            && prefs != me.recovery
        {
            out.push(Action::SetRecovery(prefs));
        }
        let name = self.name.trim();
        if !name.is_empty() && name != me.name {
            out.push(Action::Rename(name.to_string()));
        }
        if self.projects_folder != me.projects_folder {
            out.push(Action::SetProjectsFolder(self.projects_folder.clone()));
        }
        if self.ignores.list.patterns != me.extra_ignores
            || self.ignores.list.conditional != me.conditional_ignores
            || self.always_include != me.always_include
            || self.removed_defaults != me.removed_default_ignores
        {
            out.push(Action::SetIgnores {
                extra: self.ignores.list.patterns.clone(),
                conditional: self.ignores.list.conditional.clone(),
                always_include: self.always_include.clone(),
                removed_defaults: self.removed_defaults.clone(),
            });
        }
        let w = &me.watch;
        if (self.watch_on, self.every_min, self.watch_group) != (w.on, w.every_min, w.shown_group) {
            out.push(Action::SetWatch {
                on: self.watch_on,
                every_min: self.every_min,
                shown_group: self.watch_group,
            });
        }
        if self.control_api != (me.control_api == ControlApi::On) {
            out.push(Action::SetControlApi(self.control_api));
        }
        if self.control_transfers != (me.control_transfers == ControlTransfers::On) {
            out.push(Action::SetControlTransfers(self.control_transfers));
        }
        if let Some(time) = control_api::timeout(&self.remote_minutes)
            && time != me.remote_timeout
        {
            out.push(Action::SetRemoteTimeout(time));
        }
        if self.types.list != me.input_types {
            out.push(Action::SetInputTypes(self.types.list.clone()));
        }
        out.extend(self.proposals.actions(me));
        if self.receive_notes == me.block_scratchpad {
            out.push(Action::SetReceiveNotes(self.receive_notes));
        }
        if self.tours == me.hide_tours {
            out.push(Action::SetTours(self.tours));
        }
        if self.notifications != me.notifications {
            out.push(Action::SetNotifications(self.notifications));
        }
        out
    }
}

#[cfg(test)]
#[path = "draft_tests.rs"]
mod tests;
