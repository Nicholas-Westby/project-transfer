//! A chain runs a project's commands in order, and commands of this
//! computer's other projects, each in the folder of its own project. A
//! step is a command (`CommandRef`), or a group of steps, which counts as
//! one step where it stands and passes when every step that ran in it did.
//! How the steps before it went says whether a step runs (`When`), and a
//! step can run over again (`Repeat`), always up to a limit. No script is
//! put together from names, values or output.
//!
//! The same tree holds whatever stands for a command: which one it is in a
//! chain as it is saved, and all there is to read of it (`Shown`) where a
//! person looks a chain over, here or on a paired computer that may run
//! it. The chain itself never leaves this computer.

mod check;
mod command_ref;
mod elsewhere;
mod inputs;
mod review;
mod shared;
mod words;

pub use check::{
    MAX_DEPTH, MAX_NAME_CHARS, MAX_RUNS, MAX_STEPS, MAX_TIMES, MAX_WAIT_S, eligible, gone_title,
    why_gone,
};
pub use command_ref::{CommandRef, Found, Ready, Written, member, runs_in};
pub use elsewhere::{
    InChain, follow_link, forget_gone, library_follows, others_run_in, using_project,
};
pub use inputs::{Sent, StepInput, key, name};
pub use review::{Outline, Shown};
pub use shared::{
    AllowedText, allow, changed, paused, run_by_others, text_edited, text_hash, with_command,
};
pub use words::{Before, capital, seconds, titled};

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Tells every step of a chain where the primary folder of the chain's own
/// project is, so that a command of another project can work on it.
pub const CHAIN_FOLDER: &str = "CHAIN_FOLDER";

/// Whether a step runs, by how the steps before it in the same group went.
/// The first one always runs, and one that is skipped counts for nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum When {
    #[default]
    Always,
    /// The last step that ran passed.
    Success,
    /// The last step that ran failed.
    Failure,
    /// No step failed so far.
    AllPassed,
    /// A step failed, however long ago.
    AnyFailed,
}

impl When {
    /// `previous` is how the last step that ran went, if any did, and
    /// `passed` whether all of them passed.
    pub fn allows(self, previous: Option<bool>, passed: bool) -> bool {
        let Some(ok) = previous else { return true };
        match self {
            Self::Always => true,
            Self::Success => ok,
            Self::Failure => !ok,
            Self::AllPassed => passed,
            Self::AnyFailed => !passed,
        }
    }
}

/// Runs a step over again. Each time starts afresh: what an earlier time
/// did counts for none of the conditions in a group that repeats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repeat {
    pub until: Until,
    /// The most times it runs.
    pub times: u32,
    /// The seconds between one time and the next.
    #[serde(default)]
    pub wait_s: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Until {
    /// It passed: only the last time counts, so a failure that a later
    /// time makes good is none.
    Passes,
    /// It failed, which the step then counts as.
    Fails,
    /// It ran `times` times. It passed when each of them did.
    Count,
}

/// `Written` says how it is saved.
#[derive(Clone, Debug, PartialEq)]
pub struct Step<C = CommandRef> {
    pub command: C,
    pub when: When,
    pub repeat: Option<Repeat>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(bound = "C: Written")]
pub struct Group<C = CommandRef> {
    /// What its user calls it, or nothing.
    pub name: String,
    pub when: When,
    pub steps: Vec<Item<C>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<Repeat>,
}

/// A step of a chain or a group: a command, or a group of steps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged, bound = "C: Written")]
pub enum Item<C = CommandRef> {
    Step(Step<C>),
    Group(Group<C>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(bound = "C: Written")]
pub struct Chain<C = CommandRef> {
    /// Saved as "groups", from when a chain was a list of groups of
    /// commands: those still load, and an older version of the app still
    /// reads a chain that is no more than that.
    #[serde(rename = "groups")]
    pub steps: Vec<Item<C>>,
}

/// The values and the files for one command of a chain, each time it runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args {
    pub values: Vec<(String, String)>,
    pub files: Vec<(String, Vec<PathBuf>)>,
}

impl<C> Default for Chain<C> {
    fn default() -> Self {
        Chain { steps: Vec::new() }
    }
}

impl<C> Default for Group<C> {
    fn default() -> Self {
        Group {
            name: String::new(),
            when: When::default(),
            steps: Vec::new(),
            repeat: None,
        }
    }
}

impl<C> Item<C> {
    pub fn when(&self) -> When {
        match self {
            Item::Step(s) => s.when,
            Item::Group(g) => g.when,
        }
    }

    pub fn when_mut(&mut self) -> &mut When {
        match self {
            Item::Step(s) => &mut s.when,
            Item::Group(g) => &mut g.when,
        }
    }

    pub fn repeat(&self) -> Option<Repeat> {
        match self {
            Item::Step(s) => s.repeat,
            Item::Group(g) => g.repeat,
        }
    }

    pub fn repeat_mut(&mut self) -> &mut Option<Repeat> {
        match self {
            Item::Step(s) => &mut s.repeat,
            Item::Group(g) => &mut g.repeat,
        }
    }

    pub fn is_group(&self) -> bool {
        matches!(self, Item::Group(_))
    }

    /// The commands in it, counted at each place they stand.
    pub fn commands(&self) -> usize {
        match self {
            Item::Step(_) => 1,
            Item::Group(g) => g.steps.iter().map(Item::commands).sum(),
        }
    }
}

/// The number of the step at `n`, from 0, in the group numbered `within`,
/// or in the chain itself when that is "": "2", "2.1", "2.1.3".
pub fn number(within: &str, n: usize) -> String {
    match within {
        "" => (n + 1).to_string(),
        _ => format!("{within}.{}", n + 1),
    }
}

impl<C> Chain<C> {
    /// Its commands at each place they stand, with the step's number.
    pub fn numbered(&self) -> Vec<(String, &Step<C>)> {
        fn add<'a, C>(to: &mut Vec<(String, &'a Step<C>)>, items: &'a [Item<C>], within: &str) {
            for (n, item) in items.iter().enumerate() {
                let number = number(within, n);
                match item {
                    Item::Step(s) => to.push((number, s)),
                    Item::Group(g) => add(to, &g.steps, &number),
                }
            }
        }
        let mut all = Vec::new();
        add(&mut all, &self.steps, "");
        all
    }

    pub fn len_steps(&self) -> usize {
        self.steps.iter().map(Item::commands).sum()
    }

    /// The name of each group, "" for one without, with its number.
    pub fn group_names(&self) -> Vec<(String, &str)> {
        fn add<'a, C>(to: &mut Vec<(String, &'a str)>, items: &'a [Item<C>], within: &str) {
            for (n, item) in items.iter().enumerate() {
                if let Item::Group(g) = item {
                    let number = number(within, n);
                    to.push((number.clone(), &g.name));
                    add(to, &g.steps, &number);
                }
            }
        }
        let mut all = Vec::new();
        add(&mut all, &self.steps, "");
        all
    }

    /// The same chain with what `f` makes of each command, by its step's
    /// number, or the first thing `f` finds wrong.
    pub fn map<D, E>(&self, mut f: impl FnMut(&str, &C) -> Result<D, E>) -> Result<Chain<D>, E> {
        fn each<C, D, E>(
            items: &[Item<C>],
            within: &str,
            f: &mut impl FnMut(&str, &C) -> Result<D, E>,
        ) -> Result<Vec<Item<D>>, E> {
            let mut made = Vec::new();
            for (n, item) in items.iter().enumerate() {
                let number = number(within, n);
                made.push(match item {
                    Item::Step(s) => Item::Step(Step {
                        command: f(&number, &s.command)?,
                        when: s.when,
                        repeat: s.repeat,
                    }),
                    Item::Group(g) => Item::Group(Group {
                        name: g.name.clone(),
                        when: g.when,
                        steps: each(&g.steps, &number, f)?,
                        repeat: g.repeat,
                    }),
                });
            }
            Ok(made)
        }
        let steps = each(&self.steps, "", &mut f)?;
        Ok(Chain { steps })
    }
}

impl<C> Chain<C> {
    /// Has `f` change what stands for each command.
    pub fn each_mut(&mut self, mut f: impl FnMut(&mut C)) {
        fn each<C>(items: &mut [Item<C>], f: &mut impl FnMut(&mut C)) {
            for item in items {
                match item {
                    Item::Step(s) => f(&mut s.command),
                    Item::Group(g) => each(&mut g.steps, f),
                }
            }
        }
        each(&mut self.steps, &mut f);
    }
}

impl Chain {
    /// Each of its commands once, in the order they first stand.
    pub fn commands(&self) -> Vec<CommandRef> {
        let mut all = Vec::new();
        for (_, step) in self.numbered() {
            if !all.contains(&step.command) {
                all.push(step.command);
            }
        }
        all
    }
}

#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod tests;
