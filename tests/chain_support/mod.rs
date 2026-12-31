//! Short ways to write chains, and to have a host run one for a sandbox.
#![allow(dead_code)]

use project_transfer::chain::{BuiltIn, Chain, CommandRef, Does, Group, Item, Repeat, Shown};
use project_transfer::chain::{Step, Until, When};
use project_transfer::core::ChainEdit;
use project_transfer::model::{CommandId, InstanceId, Project};
use project_transfer::proposals::Runs;

pub fn chain<C>(steps: impl IntoIterator<Item = Item<C>>) -> Chain<C> {
    let steps = steps.into_iter().collect();
    Chain { steps }
}

/// What a test writes for the command of a step. The id alone of one that
/// is of the chain's own project will do.
pub trait Named {
    type As;
    fn named(self) -> Self::As;
}

macro_rules! named_as_saved {
    ($($t:ty),*) => {$(
        impl Named for $t {
            type As = Does;

            fn named(self) -> Does {
                self.into()
            }
        }
    )*};
}

named_as_saved!(CommandId, CommandRef, BuiltIn);

macro_rules! named_in_full {
    ($($t:ty),*) => {$(
        impl Named for $t {
            type As = $t;

            fn named(self) -> $t {
                self
            }
        }
    )*};
}

named_in_full!(Does, Shown, Runs, String);

/// The steps of `chain`, which are commands of its own project, as another
/// computer proposes them.
pub fn as_proposed(chain: &Chain) -> Chain<Runs> {
    let each = |_: &str, c: &Does| Ok::<_, ()>(Runs::Command(c.command().unwrap().id));
    chain.map(each).unwrap()
}

/// Runs `command` if every step before it passed.
pub fn step<C: Named>(command: C) -> Item<C::As> {
    Item::Step(Step {
        command: command.named(),
        when: When::AllPassed,
        repeat: None,
    })
}

pub fn group<C>(name: &str, steps: impl IntoIterator<Item = Item<C>>) -> Item<C> {
    Item::Group(Group {
        name: name.into(),
        when: When::AllPassed,
        steps: steps.into_iter().collect(),
        repeat: None,
    })
}

/// `item`, which runs on the condition `when`.
pub fn on<C>(when: When, mut item: Item<C>) -> Item<C> {
    *item.when_mut() = when;
    item
}

/// `item`, over again, with `wait_s` seconds in between.
pub fn again<C>(until: Until, times: u32, wait_s: u32, mut item: Item<C>) -> Item<C> {
    *item.repeat_mut() = Some(Repeat {
        until,
        times,
        wait_s,
    });
    item
}

/// `line` with `<time>` for how long something took, which is another each
/// time it runs: "Build passed in <time>.".
pub fn untimed(line: &str) -> String {
    let is_time = |s: &str| {
        s.starts_with(|c: char| c.is_ascii_digit())
            && s.ends_with(['s', 'm', 'h'])
            && s.chars().all(|c| c.is_ascii_digit() || "hms".contains(c))
    };
    match line.strip_suffix('.').and_then(|l| l.rsplit_once(' ')) {
        Some((before, time)) if is_time(time) => format!("{before} <time>."),
        _ => line.into(),
    }
}

/// `sh` where commands run in the login shell, and `powershell` where they
/// run in that.
pub fn here<'a>(sh: &'a str, powershell: &'a str) -> &'a str {
    if cfg!(windows) { powershell } else { sh }
}

/// A new chain of `p` as its user would save it, for `computers`, with the
/// texts its commands have now.
pub fn new_chain(p: &Project, name: &str, steps: Chain, computers: &[InstanceId]) -> ChainEdit {
    new_chain_in(&[], p, name, steps, computers)
}

/// The same for one that has commands of other projects too, among `all`.
pub fn new_chain_in(
    all: &[Project],
    p: &Project,
    name: &str,
    steps: Chain,
    computers: &[InstanceId],
) -> ChainEdit {
    ChainEdit {
        minimum_s: None,
        share: false,
        gated: false,
        project: p.id,
        id: None,
        name: name.into(),
        description: format!("What {name} is for"),
        seen: steps.texts(all, p),
        steps,
        computers: computers.to_vec(),
    }
}

/// The command of `p` called `label`.
pub fn named(p: &Project, label: &str) -> CommandId {
    let found = p.commands.iter().find(|c| c.label == label && !c.deleted);
    found.unwrap_or_else(|| panic!("no `{label}`")).id
}
