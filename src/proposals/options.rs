//! What else a proposed command comes with: choices that the sheet of a new
//! command has too, which this computer's user sees as they were proposed
//! and can change with Revise. None of them lets the proposing computer do
//! more than the item does without it: they ask for an approval, a limit, a
//! hidden script or no runs of its own, or say where the row goes.

use super::wire::Proposed;
use super::{alike, groups};
use crate::command_text::CommandText;
use crate::model::Command;
use crate::model::groups::{self as path, Change, Group};
use crate::model::outline::{self, INTO, LEVELS};
use crate::remote_commands;
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;
use std::ops::Not;

/// The longest rate limit that Settings offers, a day.
pub const MAX_EVERY_S: u32 = 24 * 60 * 60;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Options {
    /// Each run for another computer waits for this computer's user.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub approval: bool,
    /// The least seconds between two starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every_s: Option<NonZeroU32>,
    /// Other computers read a stand-in for its script.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub hidden: bool,
    /// The proposing computer can't run it by itself: a command only as a
    /// step of a chain, and a chain not at all.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub no_direct: bool,
    /// The group its row goes in, with the ones that one is in. Those that
    /// aren't there are made.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
}

/// The way to the group that `way` asks for, by the names of the groups
/// here that read like the ones in it, as a second one beside them would
/// pass for the first. And whether it is still to be made.
pub fn group_here(all: &[Group], way: &str) -> (String, bool) {
    let (mut within, mut names) = path::missing(all, way);
    while let Some(name) = names.first() {
        let mut beside = outline::children(all, within).into_iter();
        let Some(at) = beside.find(|i| alike(&all[*i].name, name)) else {
            break;
        };
        within = Some(at);
        names.remove(0);
    }
    let new = !names.is_empty();
    let there = within.map(|at| outline::full_name(all, at));
    let names = names.into_iter().map(String::from);
    let way: Vec<String> = there.into_iter().chain(names).collect();
    (way.join(INTO), new)
}

impl Options {
    pub fn is_empty(&self) -> bool {
        *self == Options::default()
    }

    /// Why `what` can't come with these, by the names a program gives them.
    pub(super) fn problem(&self, what: &Proposed) -> Option<String> {
        use Proposed as P;
        let environment = matches!(what, P::Environment);
        let built_in = environment || matches!(what, P::PullFiles | P::PushFiles);
        let command = matches!(what, P::New { .. } | P::Change { .. });
        let chain = matches!(what, P::NewChain { .. } | P::ChangeChain { .. });
        let new = matches!(what, P::New { .. } | P::NewChain { .. });
        let given = [
            (
                self.approval,
                "require_approval",
                command || chain || built_in,
            ),
            (
                self.every_s.is_some(),
                "rate_limit_seconds",
                command || chain || environment,
            ),
            (self.hidden, "hide_script", command),
            (self.no_direct, "run_directly", new),
            (!self.group.is_empty(), "group", new),
        ];
        let unfit = given.iter().find(|(given, _, fits)| *given && !fits);
        if let Some((_, name, _)) = unfit {
            let instead = match (*name, chain, command) {
                ("group", _, true) | ("group", true, _) => {
                    " To move a command, propose an item with \"groups\"."
                }
                ("hide_script", true, _) => " Hide the scripts of the commands it runs instead.",
                ("run_directly", _, true) | ("run_directly", true, _) => {
                    " Only that computer's user takes back who may run a command."
                }
                _ => "",
            };
            return Some(format!("This kind of item takes no \"{name}\".{instead}"));
        }
        if self.every_s.is_some_and(|s| s.get() > MAX_EVERY_S) {
            return Some(format!(
                "\"rate_limit_seconds\" is a whole number from 1 to {MAX_EVERY_S}."
            ));
        }
        if self.group.is_empty() {
            return None;
        }
        let group = Change::Create {
            group: self.group.clone(),
        };
        if let Err(why) = groups::words(&[group]) {
            return Some(why);
        }
        if path::parts(&self.group).any(|name| alike(name, "Ungrouped")) {
            return Some(
                "No group can be called \"Ungrouped\". A command without a \"group\" goes there."
                    .into(),
            );
        }
        let deep = path::parts(&self.group).count() > LEVELS;
        deep.then(|| format!("Groups go {LEVELS} levels deep at most."))
    }

    /// `text` with what of these a command keeps with its text. What it has
    /// of them already is never loosened.
    pub(super) fn onto(&self, mut text: CommandText) -> CommandText {
        text.minimum_s = self.every_s.max(text.minimum_s);
        text.local.hidden |= self.hidden;
        text
    }

    /// Whether these make `c` stricter than it is, or why they can't be
    /// asked for: it has a longer rate limit, which whoever runs it hears
    /// of from the first run that is refused.
    pub(super) fn tightens(&self, c: &Command) -> Result<bool, String> {
        if let (Some(asked), Some(has)) = (self.every_s, c.minimum_s)
            && asked < has
        {
            return Err(format!(
                "`{}` starts at most once every {} already, and only that computer's user \
                 shortens that. Leave out \"rate_limit_seconds\".",
                c.label,
                crate::units::gap(has)
            ));
        }
        Ok((self.approval && !remote_commands::gated(c))
            || (self.hidden && !c.hidden())
            || self.every_s.is_some_and(|s| Some(s) != c.minimum_s))
    }
}

#[cfg(test)]
#[path = "options_tests.rs"]
mod tests;
