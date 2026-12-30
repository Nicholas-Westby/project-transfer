//! A shared secret while its sheet is open, and the commands ticked for it.

use super::command_search::Search;
use super::secrets_settings::some_of;
use crate::model::{CommandId, Project, ProjectId};
use crate::secrets::{self, Secret, SecretId, named_in};

#[derive(Clone, Debug, PartialEq)]
pub struct SecretDraft {
    pub secret: Secret,
    /// As it was when this opened; nothing for a new one.
    pub(super) was: Option<Secret>,
    /// The commands ticked for it. None for one that is made in the sheet
    /// of a command, which is what gets it.
    pub(super) to: Option<Vec<(ProjectId, CommandId)>>,
    /// Shows the value and not dots.
    pub(super) plain: bool,
    /// Lists every command, not only the ticked ones and the ones whose
    /// script names it.
    pub(super) every: bool,
    pub(super) search: Search,
    /// Its button was pressed with something left to fix.
    pub(super) tried: bool,
    /// The name has had the keyboard once, so typing can start at once.
    pub(super) focused: bool,
}

impl SecretDraft {
    pub fn new() -> SecretDraft {
        SecretDraft {
            secret: Secret {
                id: SecretId::new_v4(),
                name: String::new(),
                value: String::new(),
            },
            was: None,
            to: Some(Vec::new()),
            plain: false,
            every: false,
            search: Search::default(),
            tried: false,
            focused: false,
        }
    }

    pub fn of(secret: &Secret, all: &[Project]) -> SecretDraft {
        let users = secrets::users(all, secret.id).into_iter();
        SecretDraft {
            secret: secret.clone(),
            was: Some(secret.clone()),
            to: Some(users.map(|(p, c)| (p.id, c.id)).collect()),
            ..SecretDraft::new()
        }
    }

    /// One for the command that is being edited, called `name` and with the
    /// value that this command alone had until now.
    pub fn for_command(name: String, value: String) -> SecretDraft {
        let mut d = SecretDraft::new();
        (d.secret.name, d.secret.value) = (name, value);
        d.to = None;
        d
    }

    /// What a new name leaves undone: the scripts of ticked commands that
    /// go on naming the old one, which nothing fills any more.
    pub(super) fn left_behind(&self, all: &[Project]) -> Option<String> {
        let old = &self.was.as_ref()?.name;
        // On Windows it is the same name with other capitals too.
        if named_in(self.secret.name.trim(), old) {
            return None;
        }
        let every = all
            .iter()
            .flat_map(|p| p.commands.iter().map(move |c| (p, c)));
        let to = self.to.as_deref().unwrap_or_default();
        let named = every.filter(|(p, c)| to.contains(&(p.id, c.id)) && named_in(&c.line, old));
        let some = some_of(&named.collect::<Vec<_>>())?;
        Some(format!(
            "The script of {some} still says `{old}`. Change it there too: nothing fills \
             `{old}` any more."
        ))
    }

    /// Whether closing it loses nothing.
    pub(super) fn untouched(&self, all: &[Project]) -> bool {
        let same = match &self.was {
            Some(was) => *was == self.secret,
            None => self.secret.name.is_empty() && self.secret.value.is_empty(),
        };
        let users = || secrets::users(all, self.secret.id).len();
        let ticks = |to: &Vec<_>| to.len() == users() && self.gets_as_saved(all);
        same && self.to.as_ref().is_none_or(ticks)
    }

    pub(super) fn gets_as_saved(&self, all: &[Project]) -> bool {
        let users = secrets::users(all, self.secret.id);
        let to = self.to.as_deref().unwrap_or_default();
        users.iter().all(|(p, c)| to.contains(&(p.id, c.id)))
    }
}

impl Default for SecretDraft {
    fn default() -> SecretDraft {
        SecretDraft::new()
    }
}
