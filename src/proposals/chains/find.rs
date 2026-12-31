//! The command that each step of a proposed chain names, found among this
//! computer's.
//!
//! In the chain's own project the proposing computer hears whether a name
//! it gives is there, as it does of any name it gives a new command. Of
//! other projects a step finds only what that computer may know of
//! (`Finder::commands`), and all else reads alike (`Finder::nowhere`):
//! one that tried names could otherwise tell which projects and commands
//! are here.
//!
//! A step that the app does itself is with the proposing computer, or it is
//! one that the chain has already: that computer reads whom those are with.

use super::super::check::Here;
use super::super::{Item, Named, NamedTask, What, text};
use super::Runs;
use crate::chain::{BuiltIn, Chain, CommandRef, Task, eligible};
use crate::model::{Command, CommandId, Project, ProjectId};
use crate::plain::{names, same};
use crate::remote_commands::allowed;
use std::collections::HashSet;

/// The chain of `p` with each command that `steps` names found. `was` is
/// what they change, if there is such a chain.
pub(super) fn found(
    (p, was): (&Project, Option<&Chain>),
    steps: &Chain<Named>,
    here: &Here,
    earlier: &[Item],
) -> Result<Chain<Runs>, String> {
    let steps = steps.clone().tidied();
    let mut each = steps.numbered().into_iter();
    let elsewhere = each.any(|(_, s)| s.command.project.is_some());
    let find = Finder {
        p,
        here,
        earlier,
        had: was.map(Chain::built_ins).unwrap_or_default(),
        read: match elsewhere {
            true => read_in_chains(here),
            false => HashSet::new(),
        },
    };
    steps.map(|step, named| find.one(step, named))
}

/// The commands that are steps of the chains the proposing computer may
/// run: it reads their names there, with those of their projects.
fn read_in_chains(here: &Here) -> HashSet<(ProjectId, CommandId)> {
    let mut read = HashSet::new();
    for p in here.projects {
        for c in &p.commands {
            let Some(chain) = &c.chain else { continue };
            if allowed(here.projects, p, c, here.from) {
                read.extend(chain.commands().iter().map(|c| (c.of(p.id), c.id)));
            }
        }
    }
    read
}

struct Finder<'a> {
    /// The chain's own project.
    p: &'a Project,
    here: &'a Here<'a>,
    earlier: &'a [Item],
    /// `read_in_chains`.
    read: HashSet<(ProjectId, CommandId)>,
    /// What the app does itself in the chain as it is.
    had: Vec<&'a BuiltIn>,
}

impl<'a> Finder<'a> {
    fn one(&self, step: &str, named: &Named) -> Result<Runs, String> {
        if let Some(asked) = &named.built_in {
            return self.built_in(step, asked).map(Runs::BuiltIn);
        }
        let name = named.name.trim();
        let Some(given) = &named.project else {
            return self.own(step, name);
        };
        let known = |q: &&Project| q.id == self.p.id || self.knows(q);
        let projects = self.here.projects.iter();
        let projects = projects.filter(|q| names(given, &q.name, q.id));
        // Only those: another one of that name is not to be heard of.
        let projects: Vec<&Project> = projects.filter(known).collect();
        match projects[..] {
            [q] if q.id == self.p.id => self.own(step, name),
            [q] => self.elsewhere(q, step, name),
            [] => Err(self.nowhere(step)),
            [q, ..] => {
                let ids: Vec<String> = projects.iter().map(|q| q.id.to_string()).collect();
                Err(format!(
                    "{} has more than one project named `{}`, which step {step} names. Give the \
                     id of one instead: {}.",
                    self.here.me,
                    q.name,
                    ids.join(", ")
                ))
            }
        }
    }

    fn built_in(&self, step: &str, asked: &NamedTask) -> Result<BuiltIn, String> {
        let (task, me, here) = (asked.task, self.here.me, self.here);
        if task == Task::Unknown {
            return Err(format!(
                "Step {step} is a built-in one that the version of Project Transfer on {me} \
                 doesn't have. Ask {me}'s user to update it, or leave that step out."
            ));
        }
        if !task.needs_computer() {
            return Ok(BuiltIn::alone(task));
        }
        let given = asked.with.as_deref().map(str::trim);
        let own = given.is_none_or(|name| names(name, here.who, here.from));
        let with = match own {
            true => Some((here.from, here.who)),
            false => self.had.iter().find_map(|b| {
                let with = b.with.as_ref()?;
                (b.task == task && same(given?, &with.name))
                    .then_some((with.id, with.name.as_str()))
            }),
        };
        let Some((id, name)) = with else {
            return Err(format!(
                "Step {step} is with a computer that {me} takes no proposal for. A built-in step \
                 is with the computer that proposes it: leave out \"computer\"."
            ));
        };
        Ok(BuiltIn {
            over: asked.over && task.copies(),
            ..BuiltIn::with(task, id, name)
        })
    }

    /// Whether the proposing computer may know of a command of `q` that a
    /// step can run.
    fn knows(&self, q: &'a Project) -> bool {
        let adds = |(_, i): (usize, &Item)| matches!(i.what, What::New(_));
        self.here.both.contains(&q.id)
            || self.items_of(q).any(adds)
            || self.commands(q).next().is_some()
    }

    /// The commands of `q`, another project, that a step can run and that
    /// the proposing computer may know of: every one where it has the
    /// project too, as it is told their names to propose groups of them
    /// (`proposals::layout`), and else those that run for it, by themselves
    /// or in a chain.
    fn commands(&self, q: &'a Project) -> impl Iterator<Item = &'a Command> {
        let (projects, from) = (self.here.projects, self.here.from);
        let any = self.here.both.contains(&q.id);
        let read = |c: &Command| self.read.contains(&(q.id, c.id));
        let known = move |c: &&Command| any || read(c) || allowed(projects, q, c, from);
        q.commands.iter().filter(|c| eligible(c)).filter(known)
    }

    fn elsewhere(&self, q: &'a Project, step: &str, name: &str) -> Result<Runs, String> {
        if let Some(at) = self.added(q, name) {
            return Ok(Runs::Item(at));
        }
        let found = self.commands(q).filter(|c| self.called(q, c, name));
        match found.collect::<Vec<_>>()[..] {
            [c] => Ok(Runs::Elsewhere(CommandRef::new(q.id, c.id, self.p.id))),
            [] => Err(self.nowhere(step)),
            _ => Err(self.twins(q, step, name)),
        }
    }

    /// The same words whatever isn't there, or isn't to be heard of: the
    /// project, a command of that name in it, or one that a step can run.
    fn nowhere(&self, step: &str) -> String {
        format!(
            "Step {step} names no command of another project that {} tells this computer of. In a \
             project both computers have, take the name or id of a command, not of a chain, from \
             GET /v1/groups?computer=<its name or id>. In any other, name one that GET \
             /v1/commands lists, also as a step of a chain there. For a new command, put the item \
             that adds it before the chain.",
            self.here.me
        )
    }

    fn own(&self, step: &str, name: &str) -> Result<Runs, String> {
        let p = self.p;
        if let Some(at) = self.added(p, name) {
            return Ok(Runs::Item(at));
        }
        let live = p.commands.iter().filter(|c| !c.deleted);
        let found = live.filter(|c| self.called(p, c, name));
        let c = match found.collect::<Vec<_>>()[..] {
            [c] => c,
            [] => {
                return Err(format!(
                    "`{}` on {} has no command named `{}`, which step {step} names. {} For a new \
                     command, put the item that adds it before the chain.",
                    p.name,
                    self.here.me,
                    short(name),
                    self.runs_there()
                ));
            }
            _ => return Err(self.twins(p, step, name)),
        };
        if !eligible(c) {
            return Err(format!(
                "Step {step} names `{}`, which is a chain or a built-in command. A chain runs \
                 only commands: name the ones it is to run.",
                c.label
            ));
        }
        Ok(Runs::Command(c.id))
    }

    fn twins(&self, q: &Project, step: &str, name: &str) -> String {
        let me = self.here.me;
        let lists = match self.here.both.contains(&q.id) {
            true => "GET /v1/groups?computer=<its name or id>",
            false => "GET /v1/commands?brief",
        };
        format!(
            "`{}` on {me} has more than one command named `{}`, which step {step} names. Give the \
             id of one {lists} lists, or ask {me}'s user to rename one.",
            q.name,
            short(name)
        )
    }

    /// The earlier items about `q`, with their places in the proposal.
    fn items_of(&self, q: &Project) -> impl Iterator<Item = (usize, &'a Item)> {
        let items = self.earlier.iter().enumerate();
        let project = q.id;
        items.filter(move |(_, i)| i.project == project)
    }

    /// The item that adds a command called `name` to `q`.
    fn added(&self, q: &Project, name: &str) -> Option<usize> {
        let mut items = self.items_of(q);
        let adds = |i: &Item| matches!(&i.what, What::New(n) if same(name, &n.label));
        items.find(|(_, i)| adds(i)).map(|(at, _)| at)
    }

    /// Whether `name` is what `c` of `q` is called, or what an earlier item
    /// has it called.
    fn called(&self, q: &Project, c: &Command, name: &str) -> bool {
        let renames = |i: &Item| match &i.what {
            What::Change(change) if change.command == c.id => {
                change.label.as_ref().is_some_and(|l| same(name, l))
            }
            _ => false,
        };
        names(name, &c.label, c.id) || self.items_of(q).any(|(_, i)| renames(i))
    }

    /// The commands of the chain's own project that the proposing computer
    /// may know of.
    fn runs_there(&self) -> String {
        let (p, here) = (self.p, self.here);
        let each = p.commands.iter().filter(|c| eligible(c));
        let names: Vec<String> = each
            .filter(|c| allowed(here.projects, p, c, here.from))
            .map(|c| format!("`{}`", c.label))
            .collect();
        match names.is_empty() {
            true => "It runs none there for this computer.".into(),
            false => format!("It runs {} there for this computer.", names.join(", ")),
        }
    }
}

fn short(name: &str) -> String {
    name.chars().take(text::MAX_LABEL_CHARS).collect()
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
