//! What a step of a saved chain does: it runs a command of a project here,
//! or something the app does itself.

use super::{BuiltIn, Chain, CommandRef, Written};
use crate::model::{CommandId, InstanceId, LocalShare, Project, ProjectId, SharedCommand};
use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq)]
pub enum Does {
    Command(CommandRef),
    BuiltIn(BuiltIn),
}

impl From<CommandRef> for Does {
    fn from(which: CommandRef) -> Does {
        Does::Command(which)
    }
}

impl From<CommandId> for Does {
    /// A command of the chain's own project.
    fn from(id: CommandId) -> Does {
        Does::Command(id.into())
    }
}

impl From<BuiltIn> for Does {
    fn from(b: BuiltIn) -> Does {
        Does::BuiltIn(b)
    }
}

impl Does {
    pub fn command(&self) -> Option<CommandRef> {
        match self {
            Does::Command(which) => Some(*which),
            Does::BuiltIn(_) => None,
        }
    }

    pub fn command_mut(&mut self) -> Option<&mut CommandRef> {
        match self {
            Does::Command(which) => Some(which),
            Does::BuiltIn(_) => None,
        }
    }

    pub fn built_in(&self) -> Option<&BuiltIn> {
        match self {
            Does::Command(_) => None,
            Does::BuiltIn(b) => Some(b),
        }
    }
}

/// An older version of the app reads past what a built-in step does. It
/// then finds no command of the step's id, and says that one is missing.
impl Written for Does {
    type As = CommandId;
    type Of = ProjectId;
    type App = BuiltIn;

    fn written(&self) -> (Cow<'_, CommandId>, Option<&ProjectId>, Option<&BuiltIn>) {
        match self {
            Does::Command(which) => (Cow::Borrowed(&which.id), which.project.as_ref(), None),
            Does::BuiltIn(b) => (Cow::Owned(b.id()), None, Some(b)),
        }
    }

    fn read(id: CommandId, project: Option<ProjectId>, app: Option<BuiltIn>) -> Does {
        match app {
            Some(b) => Does::BuiltIn(b),
            None => Does::Command(CommandRef { id, project }),
        }
    }
}

impl Chain {
    /// Each of its commands once, in the order they first stand.
    pub fn commands(&self) -> Vec<CommandRef> {
        self.each_once(Does::command)
    }

    /// The same for what the app does itself in it.
    pub fn built_ins(&self) -> Vec<&BuiltIn> {
        self.each_once(Does::built_in)
    }

    fn each_once<'a, T: PartialEq>(&'a self, of: impl Fn(&'a Does) -> Option<T>) -> Vec<T> {
        let mut all = Vec::new();
        for (_, step) in self.numbered() {
            all.extend(of(&step.command).filter(|found| !all.contains(found)));
        }
        all
    }

    /// Whether the two do the same: a computer that a step is with can have
    /// got another name.
    pub fn does_as(&self, other: &Chain) -> bool {
        let nameless = |c: &Chain| {
            let mut c = c.clone();
            c.each_mut(|does| {
                if let Does::BuiltIn(BuiltIn { with: Some(w), .. }) = does {
                    w.name.clear();
                }
            });
            c
        };
        self == other || nameless(self) == nameless(other)
    }

    /// Has the steps with the computer `id` name it as it is called now.
    fn call(&mut self, id: InstanceId, name: &str) -> bool {
        let mut changed = false;
        self.each_mut(|does| {
            if let Does::BuiltIn(b) = does
                && let Some(with) = b.with.as_mut().filter(|w| w.id == id)
                && with.name != name
            {
                with.name = name.into();
                changed = true;
            }
        });
        changed
    }
}

/// Whether each step that is with the paired computer `id` calls it `name`.
pub fn calls(all: &[Project], library: &[SharedCommand], id: InstanceId, name: &str) -> bool {
    let here = all.iter().flat_map(|p| &p.commands);
    let here = here.filter_map(|c| c.chain.as_ref());
    let shared = library.iter().filter_map(|s| match &s.local {
        Some(LocalShare::Chain(chain)) => Some(chain),
        _ => None,
    });
    let steps = here.chain(shared).flat_map(Chain::numbered);
    let mut with = steps.filter_map(|(_, s)| s.command.built_in()?.with.as_ref());
    with.all(|w| w.id != id || w.name == name)
}

/// The paired computer `id` is now called `name`: the chains with steps for
/// it say so, and whoever may run one still may. False where none did.
pub fn called(
    all: &mut [Project],
    library: &mut [SharedCommand],
    id: InstanceId,
    name: &str,
) -> bool {
    let mut changed = false;
    for c in all.iter_mut().flat_map(|p| &mut p.commands) {
        let Some(chain) = &mut c.chain else { continue };
        let was = super::review::hash(chain);
        if !chain.call(id, name) {
            continue;
        }
        changed = true;
        if let Some(r) = c.remote.as_mut().filter(|r| r.allowed_hash == was) {
            r.allowed_hash = super::review::hash(chain);
        }
    }
    for s in library {
        if let Some(LocalShare::Chain(chain)) = &mut s.local {
            changed |= chain.call(id, name);
        }
    }
    changed
}
