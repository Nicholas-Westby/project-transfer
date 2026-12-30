//! Shared secrets: values that several commands need, such as an access
//! token, each saved once. A command gets one only where this computer's
//! user added it, as an environment variable of the secret's name. They
//! stay on this computer: no transfer, offer, proposal, API answer, log or
//! run history carries one, and only the commands and backups do.

use crate::chain::CHAIN_FOLDER;
use crate::model::{Command, CommandId, Project, ProjectId};
use crate::remote_commands::{self, MAX_INPUT_BYTES};
use crate::shared_commands::stamp_after;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub type SecretId = Uuid;

/// The most there can be, as each one is listed where a command is edited.
pub const MAX_SECRETS: usize = 100;
/// The longest name, in characters.
pub const MAX_NAME: usize = 64;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Secret {
    pub id: SecretId,
    /// The variable that a command reads it by, such as `GITHUB_TOKEN`.
    pub name: String,
    pub value: String,
}

/// Not its value, which nothing may log.
impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Secret").field("name", &self.name).finish()
    }
}

/// Variables that the system, its shell or the loader goes by. With one of
/// them changed, a command runs other programs than its script says, or
/// none at all.
const RESERVED: [&str; 27] = [
    "PATH",
    "PATHEXT",
    "PSMODULEPATH",
    "PSEXECUTIONPOLICYPREFERENCE",
    "COMSPEC",
    "SYSTEMROOT",
    "SYSTEMDRIVE",
    "WINDIR",
    "HOME",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "PROGRAMDATA",
    "TEMP",
    "TMP",
    "TMPDIR",
    "SHELL",
    "SHELLOPTS",
    "BASHOPTS",
    "PWD",
    "CDPATH",
    "FPATH",
    "IFS",
    "ENV",
    "BASH_ENV",
    "ZDOTDIR",
    "PROJECT_TRANSFER_HOME",
];

/// Why no variable of a secret can be called `name`, whatever else there
/// is.
fn unfit(name: &str) -> Option<String> {
    let letter = |c: char| c.is_ascii_alphabetic() || c == '_';
    if name.is_empty() {
        return Some("Enter a name for the secret.".into());
    }
    if !name.starts_with(letter) || !name.chars().all(|c| letter(c) || c.is_ascii_digit()) {
        return Some("Use letters, digits and underscores, and start with a letter.".into());
    }
    if name.len() > MAX_NAME {
        return Some(format!("Use up to {MAX_NAME} characters for the name."));
    }
    // As Windows reads them, wherever this is: a backup can move there.
    let upper = name.to_ascii_uppercase();
    if upper.starts_with("INPUT_") {
        return Some(
            "Names that start with INPUT_ are for what a run asks for. Choose another name.".into(),
        );
    }
    if upper == CHAIN_FOLDER {
        return Some(format!(
            "In a chain, {CHAIN_FOLDER} is the chain's own folder. Choose another name."
        ));
    }
    let loader = ["LD_", "DYLD_"]
        .iter()
        .any(|start| upper.starts_with(start));
    if loader || RESERVED.contains(&upper.as_str()) {
        return Some(format!(
            "The system uses {name} itself. Choose another name, such as MY_{upper}."
        ));
    }
    None
}

impl Secret {
    /// Why `name` won't do for this one beside `all`, which may have it.
    pub fn name_problem(&self, all: &[Secret]) -> Option<String> {
        let name = self.name.trim();
        if let Some(why) = unfit(name) {
            return Some(why);
        }
        let mut others = all.iter().filter(|s| s.id != self.id);
        let taken = others.find(|s| s.name.eq_ignore_ascii_case(name))?;
        Some(format!(
            "There is already a secret called {}. Choose another name.",
            taken.name
        ))
    }

    pub fn value_problem(&self) -> Option<&'static str> {
        if self.value.is_empty() {
            return Some("Enter the value.");
        }
        let long = self.value.len() > MAX_INPUT_BYTES || self.value.contains('\0');
        long.then_some("Use a value of up to 16 KiB without null characters.")
    }

    /// Why it can't be saved among `all`.
    pub fn problem(&self, all: &[Secret]) -> Option<String> {
        let full = all.len() >= MAX_SECRETS && all.iter().all(|s| s.id != self.id);
        if full {
            return Some(format!(
                "{MAX_SECRETS} secrets is the most. Delete one to add another."
            ));
        }
        let value = || self.value_problem().map(String::from);
        self.name_problem(all).or_else(value)
    }
}

/// Whether a secret can be added to `c`: what else there is runs no text.
pub fn takes(c: &Command) -> bool {
    !c.deleted && c.chain.is_none() && remote_commands::builtin(c).is_none()
}

/// Whether `c` gets the secret `id`.
pub fn has(c: &Command, id: SecretId) -> bool {
    let local = c.remote.as_ref().map(|r| &r.local);
    takes(c) && local.is_some_and(|l| l.secrets.contains(&id))
}

/// The commands that get the secret `id`, with their projects.
pub fn users(all: &[Project], id: SecretId) -> Vec<(&Project, &Command)> {
    let each = all
        .iter()
        .flat_map(|p| p.commands.iter().map(move |c| (p, c)));
    each.filter(|(_, c)| has(c, id)).collect()
}

/// Adds the secret `id` to the commands `to`, and takes it off all others.
/// Returns how many changed.
pub fn give(
    all: &mut [Project],
    id: SecretId,
    to: &[(ProjectId, CommandId)],
    now_ms: i64,
) -> usize {
    let mut changed = 0;
    for p in all {
        for c in p.commands.iter_mut().filter(|c| takes(c)) {
            let gets = to.contains(&(p.id, c.id));
            if gets == has(c, id) {
                continue;
            }
            let mut local = c.local();
            local.secrets.retain(|s| *s != id);
            if gets {
                local.secrets.push(id);
            }
            let was_kept = remote_commands::kept_here(c);
            remote_commands::configure(c, local);
            // From now on it stays here: that has to win over the copies
            // other computers hold, as with its first ticked computer.
            if !was_kept && c.linked_to.is_none() {
                c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms);
            }
            changed += 1;
        }
    }
    changed
}

/// Takes the ones that aren't among `secrets` off every command. One can
/// be deleted while a sheet still has it ticked, and a command that names
/// one that is gone would stay on this computer with nothing to show why.
pub(crate) fn forget_gone(all: &mut [Project], secrets: &[Secret]) {
    for c in all.iter_mut().flat_map(|p| &mut p.commands) {
        if let Some(remote) = &mut c.remote {
            let known = |id: &SecretId| secrets.iter().any(|s| s.id == *id);
            remote.local.secrets.retain(known);
        }
    }
}

/// `env` with the secrets that `c` gets, which win over a value saved for
/// that command alone. None of a name that a file made up can replace what
/// a run was given or the system's own.
pub(crate) fn merged(
    c: &Command,
    mut env: Vec<(String, String)>,
    all: &[Secret],
) -> Vec<(String, String)> {
    for s in all.iter().filter(|s| has(c, s.id)) {
        if unfit(&s.name).is_some() {
            continue;
        }
        env.retain(|(name, _)| match cfg!(windows) {
            true => !name.eq_ignore_ascii_case(&s.name),
            false => *name != s.name,
        });
        env.push((s.name.clone(), s.value.clone()));
    }
    env
}

/// What a script writes to read the variable `name`.
pub fn read_as(name: &str) -> String {
    match cfg!(windows) {
        true => format!("$env:{name}"),
        false => format!("${name}"),
    }
}

/// Whether the script `line` names the variable `name`, however its shell
/// writes that. Capitals don't count on Windows.
pub fn named_in(line: &str, name: &str) -> bool {
    if cfg!(windows) {
        return names(&line.to_ascii_lowercase(), &name.to_ascii_lowercase());
    }
    names(line, name)
}

fn names(line: &str, name: &str) -> bool {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let alone = |(at, found): (usize, &str)| {
        let before = line[..at].chars().next_back();
        let after = line[at + found.len()..].chars().next();
        !before.is_some_and(part) && !after.is_some_and(part)
    };
    !name.is_empty() && line.match_indices(name).any(alone)
}

#[cfg(test)]
#[path = "secrets_tests.rs"]
mod tests;
