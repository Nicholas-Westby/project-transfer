//! Short ways to write chains and the projects they run in, for tests.

use super::{BuiltIn, Chain, CommandRef, Does, Group, Item, Ready, Repeat, Shown, Step};
use super::{Until, When};
use crate::model::{Command, Folder, Os, Project};
use crate::proposals::Runs;
use uuid::Uuid;

pub fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

pub fn chain<C>(steps: impl IntoIterator<Item = Item<C>>) -> Chain<C> {
    let steps = steps.into_iter().collect();
    Chain { steps }
}

/// What a test writes for the command of a step. The id alone of one that
/// is of the chain's own project will do, or that command.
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

named_as_saved!(Uuid, CommandRef, BuiltIn);

impl Named for Command {
    type As = Ready;

    fn named(self) -> Ready {
        let p = project(Vec::new());
        Ready {
            command: self,
            project: p.id,
            from: None,
            primary: p.primary,
            folder: p.folders[0].local_path.clone(),
            built_in: None,
        }
    }
}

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

named_in_full!(Does, Shown, Runs, crate::proposals::Named, i32);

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

impl<C> Item<C> {
    pub fn on(mut self, when: When) -> Self {
        *self.when_mut() = when;
        self
    }

    pub fn times(mut self, until: Until, times: u32) -> Self {
        *self.repeat_mut() = Some(Repeat {
            until,
            times,
            wait_s: 0,
        });
        self
    }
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

/// The end of a command that fails, for the shell of this system. It counts
/// its runs in a file where it runs and fails when there were as many as
/// `op`, such as `-lt`, and `runs` say: sh and PowerShell both know those.
pub fn fails_when(op: &str, runs: u32) -> String {
    if cfg!(windows) {
        format!("Add-Content runs x; if (@(Get-Content runs).Count {op} {runs}) {{ exit 1 }}")
    } else {
        format!("echo x >> runs; if [ $(wc -l < runs) {op} {runs} ]; then exit 1; fi")
    }
}

pub fn command(n: u128, label: &str, line: &str) -> Command {
    Command {
        id: id(n),
        chain: None,
        label: label.into(),
        line: line.into(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::Linux,
        updated_at_ms: 10,
        deleted: false,
        confirm: false,
        minimum_s: None,
        last_run_hash: None,
        linked_to: None,
        remote: None,
    }
}

/// The chain `steps` as the command `n`.
pub fn saved(n: u128, label: &str, steps: Chain) -> Command {
    Command {
        chain: Some(steps.tidied()),
        ..command(n, label, "")
    }
}

/// `garden`, whose one folder is on this computer, with `commands`.
pub fn project(commands: Vec<Command>) -> Project {
    project_of(500, "garden", commands)
}

/// `tools`, another one like it.
pub fn tools(commands: Vec<Command>) -> Project {
    project_of(600, "tools", commands)
}

fn project_of(n: u128, name: &str, commands: Vec<Command>) -> Project {
    let folder = Folder {
        id: id(n + 1),
        name: name.into(),
        local_path: Some(format!("/home/me/Dev/{name}").into()),
    };
    Project {
        id: id(n),
        name: name.into(),
        primary: folder.id,
        folders: vec![folder],
        commands,
        last_transfer: None,
        description: Default::default(),
    }
}
