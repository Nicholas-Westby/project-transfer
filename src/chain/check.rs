//! What a chain may be. A paired computer's chain is held to the same
//! limits before this one shows it, as that computer may be changed to
//! send anything.

use super::{Chain, CommandRef, Does, Group, Item, Task, member, number};
use crate::model::{Command, Project};
use crate::units;

/// How far groups go inside groups: past this, the editor has no room to
/// show where a step stands.
pub const MAX_DEPTH: usize = 5;
/// The most commands in a chain, counted at each place they stand: as many
/// as a person can look over.
pub const MAX_STEPS: usize = 100;
/// The most of a group's name.
pub const MAX_NAME_CHARS: usize = 100;
/// The most times a step runs over again.
pub const MAX_TIMES: u32 = 1000;
/// The longest wait between two times, in seconds.
pub const MAX_WAIT_S: u32 = 3600;
/// The most times one command runs in one run of a chain. Groups that
/// repeat inside groups that repeat multiply, and a limit that takes years
/// to reach is none.
pub const MAX_RUNS: u64 = 10_000;

/// Whether `c` can be a step. Other chains and deleted commands never are,
/// and a step that does what a built-in command does goes by itself
/// (`BuiltIn`), not by a row of the project.
pub fn eligible(c: &Command) -> bool {
    !c.deleted && c.chain.is_none() && crate::remote_commands::builtin(c).is_none()
}

impl Chain {
    /// Why this chain of `p` can't run with the commands that `p` and the
    /// other projects of this computer, `all`, have now, and what to do
    /// about it.
    pub fn check(&self, all: &[Project], p: &Project) -> Result<(), String> {
        self.check_shape()?;
        for (n, s) in self.numbered() {
            let why = match &s.command {
                Does::Command(which) if member(all, p, *which).is_none() => {
                    why_gone(all, p, &n, *which)
                }
                Does::BuiltIn(b) if b.task == Task::Unknown => format!(
                    "Step {n} does something that this version of Project Transfer doesn't have"
                ),
                _ => continue,
            };
            return Err(format!(
                "{why}. Choose another command for it, or remove the step."
            ));
        }
        Ok(())
    }
}

/// What stands for the command `which` of a chain of `p` that can't be
/// found: its name, where the deletion left that, with the project it is
/// gone from if that is another one that is still here.
pub fn gone_title(all: &[Project], p: &Project, which: CommandRef) -> String {
    let from = which.project.and_then(|id| all.iter().find(|p| p.id == id));
    let of = from.or(which.project.is_none().then_some(p));
    let was = of.and_then(|of| of.commands.iter().find(|c| c.id == which.id));
    let label = match was {
        Some(c) if !c.label.is_empty() => format!("{} (deleted)", c.label),
        _ => "Missing command".into(),
    };
    super::titled(&label, from.map(|p| p.name.as_str()))
}

/// Why the command `which` of step `n` of a chain of `p` can't be found: a
/// sentence without its end, for what follows from it.
pub fn why_gone(all: &[Project], p: &Project, n: &str, which: CommandRef) -> String {
    let command = format!("The command of step {n} is gone from");
    match which.project.filter(|id| *id != p.id) {
        None => format!("{command} this project"),
        Some(id) => match all.iter().find(|p| p.id == id) {
            Some(other) => format!("{command} the project {}", other.name),
            None => format!("The project of step {n} is no longer on this computer"),
        },
    }
}

impl<C> Chain<C> {
    /// The chain as it is saved. The first step of a group always runs, so
    /// it keeps no condition that would come back once it moves.
    pub fn tidied(mut self) -> Self {
        fn each<C>(items: &mut [Item<C>]) {
            for (n, item) in items.iter_mut().enumerate() {
                if n == 0 {
                    *item.when_mut() = Default::default();
                }
                if let Item::Group(g) = item {
                    g.name = g.name.trim().to_string();
                    each(&mut g.steps);
                }
            }
        }
        each(&mut self.steps);
        self
    }

    /// Why no chain may be like this one, whatever its commands are.
    pub fn check_shape(&self) -> Result<(), String> {
        if self.steps.is_empty() {
            return Err("Add a step to the chain.".into());
        }
        items(&self.steps, "", 1)?;
        let steps = self.len_steps();
        if steps > MAX_STEPS {
            return Err(format!(
                "The chain has {steps} steps, and {MAX_STEPS} is the most one can have. Split \
                 it, or have one command do the work of several."
            ));
        }
        Ok(())
    }
}

/// `times` is how often everything around these steps has them run.
fn items<C>(list: &[Item<C>], within: &str, times: u64) -> Result<(), String> {
    for (n, item) in list.iter().enumerate() {
        let number = number(within, n);
        let times = times * repeats(item, &number)?;
        match item {
            Item::Step(_) if times > MAX_RUNS => {
                return Err(format!(
                    "Step {number} could run {} times, and {} is the most. Lower how often it \
                     repeats, or a group it is in.",
                    units::count(times as usize),
                    units::count(MAX_RUNS as usize)
                ));
            }
            Item::Step(_) => {}
            Item::Group(g) => group(g, &number, times)?,
        }
    }
    Ok(())
}

fn group<C>(g: &Group<C>, number: &str, times: u64) -> Result<(), String> {
    // Looked at before what is in it, so that nothing goes deeper.
    if number.split('.').count() > MAX_DEPTH {
        return Err(format!(
            "Groups go at most {MAX_DEPTH} deep. Move group {number} out of the one it is in."
        ));
    }
    if g.name.chars().count() > MAX_NAME_CHARS {
        return Err(format!(
            "The name of group {number} is over {MAX_NAME_CHARS} characters. Give it a shorter \
             one."
        ));
    }
    if g.steps.is_empty() {
        return Err(format!("Add a step to group {number}, or remove it."));
    }
    items(&g.steps, number, times)
}

/// How often `item` has itself run, at most.
fn repeats<C>(item: &Item<C>, number: &str) -> Result<u64, String> {
    let Some(r) = item.repeat() else {
        return Ok(1);
    };
    let what = match item.is_group() {
        true => "group",
        false => "step",
    };
    if r.times == u32::MAX || r.wait_s == u32::MAX {
        return Err(format!(
            "Enter whole numbers within the limits for {what} {number}."
        ));
    }
    if !(2..=MAX_TIMES).contains(&r.times) {
        return Err(format!(
            "Choose from 2 to {} times for {what} {number}, not {}.",
            units::count(MAX_TIMES as usize),
            units::count(r.times as usize)
        ));
    }
    if r.wait_s > MAX_WAIT_S {
        return Err(format!(
            "Choose at most {} seconds between two times of {what} {number}, not {}.",
            units::count(MAX_WAIT_S as usize),
            units::count(r.wait_s as usize)
        ));
    }
    Ok(r.times.into())
}
