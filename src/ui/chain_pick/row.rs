//! A row of the menu for a step, and what choosing it does.

use crate::chain::{CommandRef, Does, Task, titled};
use crate::model::{InstanceId, ProjectId};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    /// The commands of the chain's own project.
    Own,
    /// The other projects that have commands.
    Others,
    /// The commands of one of those.
    Of(ProjectId),
    /// What the app does itself.
    BuiltIn,
}

/// What a step is to do, as a row stands for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pick {
    Command(CommandRef),
    BuiltIn(Task, Option<InstanceId>),
}

impl Pick {
    pub fn of(does: &Does) -> Pick {
        match does {
            Does::Command(which) => Pick::Command(*which),
            Does::BuiltIn(b) => Pick::BuiltIn(b.task, b.with.as_ref().map(|w| w.id)),
        }
    }
}

/// What choosing a row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Goes {
    To(Page),
    Take(Pick),
}

/// What a row is to the page it is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Take,
    /// What the step does now, where it stands under no project's name.
    Present,
    On,
    Back,
}

/// What rows stand under together, which isn't told by its name: two
/// projects or two computers can have one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Head {
    Project(ProjectId),
    BuiltIn,
    Here,
    Computer(InstanceId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row<'a> {
    pub title: Cow<'a, str>,
    pub way: Way,
    /// In small letters at its end.
    pub detail: String,
    /// What a command runs.
    pub script: Option<&'a str>,
    /// What the app does itself, in words.
    pub about: Option<String>,
    /// What the project of a command is called, if it isn't the chain's own.
    pub of: Option<&'a str>,
    pub head: Option<(Head, &'a str)>,
    pub goes: Goes,
}

impl Row<'_> {
    pub fn shown(&self) -> String {
        match self.way {
            Way::Back => format!("‹  {}", self.title),
            Way::Present => titled(&self.title, self.of),
            Way::On | Way::Take => self.title.to_string(),
        }
    }

    /// What a screen reader says of it, which sees no arrow or heading.
    pub fn said(&self) -> String {
        match (self.way, self.goes) {
            (Way::Back, Goes::To(Page::Own)) => {
                format!("{}, back to this project's commands", self.title)
            }
            (Way::Back, Goes::To(Page::Of(_))) => format!("{}, back", self.title),
            (Way::Back, _) => format!("{}, back to the projects", self.title),
            _ => titled(&self.title, self.of),
        }
    }
}
