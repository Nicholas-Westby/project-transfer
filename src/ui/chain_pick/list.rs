//! What the menu for the command of a step lists: this project's commands,
//! the other projects that have some, those of one of them, or what was
//! typed for, here first and then in the others.

use crate::chain::{CommandRef, eligible, member, runs_in, titled};
use crate::model::{Command, Project, ProjectId};
use crate::plain::caseless;
use crate::ui::command_search::matches;
use crate::ui::widgets::plural;
use std::collections::HashSet;

/// How many commands of other projects show at once for what is typed.
const SHOWN: usize = 30;

/// The way on to the other projects, and the head of what it leads to.
const OTHERS: &str = "From another project";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    /// The commands of the chain's own project.
    Own,
    /// The other projects that have commands.
    Others,
    /// The commands of one of those.
    Of(ProjectId),
}

/// What choosing a row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Goes {
    To(Page),
    Take(CommandRef),
}

/// What a row is to the page it is on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Command,
    /// The one the step has, where it stands under no project's name.
    Present,
    On,
    Back,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row<'a> {
    title: &'a str,
    way: Way,
    /// In small letters at its end.
    pub detail: String,
    /// What a command runs.
    pub line: Option<&'a str>,
    /// What the project of a command is called, if it isn't the chain's own.
    pub of: Option<&'a str>,
    pub goes: Goes,
}

impl Row<'_> {
    pub fn shown(&self) -> String {
        match self.way {
            Way::Back => format!("‹  {}", self.title),
            Way::Present => titled(self.title, self.of),
            Way::On | Way::Command => self.title.into(),
        }
    }

    /// What a screen reader says of it, which sees no arrow or heading.
    pub fn said(&self) -> String {
        match (self.way, self.goes) {
            (Way::Back, Goes::To(Page::Own)) => {
                format!("{}, back to this project's commands", self.title)
            }
            (Way::Back, _) => format!("{}, back to the projects", self.title),
            _ => titled(self.title, self.of),
        }
    }

    /// The project that `of` names.
    pub fn project(&self) -> Option<ProjectId> {
        match self.goes {
            Goes::Take(which) => which.project,
            Goes::To(_) => None,
        }
    }
}

#[derive(Debug)]
pub struct List<'a> {
    /// The way back to the page before this one.
    pub back: Option<Row<'a>>,
    pub rows: Vec<Row<'a>>,
    /// Whether the commands of another project stand under its name.
    pub headed: bool,
    /// How many more were found than show.
    pub more: usize,
    /// What stays in sight under the rows.
    pub end: Vec<Row<'a>>,
}

impl<'a> List<'a> {
    /// For a step of a chain of `p` that has the command `present` now, on
    /// `page` or, once there is some, for `text`.
    pub fn new(
        (all, p): (&'a [Project], &'a Project),
        page: Page,
        text: &str,
        present: Option<CommandRef>,
    ) -> List<'a> {
        let query = caseless(text.trim());
        let others = sorted(all, p);
        // Without commands of its own, there is nothing to pass on the way.
        let home = p.commands.iter().any(eligible).then_some(Page::Own);
        let page = match (page, home, &others[..]) {
            (Page::Own, None, [one]) => Page::Of(one.id),
            (Page::Own, None, [_, ..]) => Page::Others,
            // One that went meanwhile.
            (Page::Of(id), ..) if !others.iter().any(|o| o.id == id) => Page::Others,
            _ => page,
        };
        let mut list = List {
            back: None,
            rows: Vec::new(),
            headed: false,
            more: 0,
            end: Vec::new(),
        };
        match page {
            Page::Own => {
                list.add(p, p, &query);
                match query.is_empty() {
                    true => list.end = end((all, p), &others, present),
                    false => list.add_found(p, &others, &query),
                }
            }
            Page::Others => {
                list.back = home.map(|own| way(OTHERS, Way::Back, own));
                match query.is_empty() {
                    true => list.rows = others.iter().map(|o| project(p, o)).collect(),
                    false => list.add_found(p, &others, &query),
                }
            }
            Page::Of(id) => {
                if let Some(one) = others.iter().find(|o| o.id == id) {
                    // With one other project there is no list of them.
                    let from = match others.len() {
                        1 => home,
                        _ => Some(Page::Others),
                    };
                    list.back = from.map(|from| way(&one.name, Way::Back, from));
                    list.headed = list.back.is_none();
                    list.add(p, one, &query);
                }
            }
        }
        if let Some(present) = present {
            let mut rows = list.rows.iter_mut().chain(&mut list.end);
            if let Some(row) = rows.find(|r| r.goes == Goes::Take(present)) {
                row.detail = "Current".into();
            }
        }
        list
    }

    /// Every row that can be chosen, from the top.
    pub fn each(&self) -> impl Iterator<Item = &Row<'a>> {
        self.back.iter().chain(&self.rows).chain(&self.end)
    }

    /// Where a list begins: after the way back.
    pub fn first(&self) -> usize {
        let last = self.each().count().saturating_sub(1);
        usize::from(self.back.is_some()).min(last)
    }

    pub fn place(&self, goes: Goes) -> Option<usize> {
        self.each().position(|r| r.goes == goes)
    }

    /// The row that led on to the page `from`, if this is where it stands.
    pub fn led(&self, from: Page) -> Option<usize> {
        let on = |r: &Row| r.way == Way::On && r.goes == Goes::To(from);
        self.each().position(on)
    }

    fn add(&mut self, p: &Project, of: &'a Project, query: &str) {
        let found = found(of, query, "").into_iter();
        self.rows.extend(found.map(|c| command(p, of, c)));
    }

    /// The commands of `others` that fit `query`, by project: those first
    /// where it is in a command's name.
    fn add_found(&mut self, p: &Project, others: &[&'a Project], query: &str) {
        let each = others.iter().map(|o| (*o, found(o, query, &o.name)));
        let mut each: Vec<_> = each.filter(|(_, theirs)| !theirs.is_empty()).collect();
        let named = |o: &Project, c: &Command| matches(query, &[&c.label, &o.name]);
        each.sort_by_key(|(o, theirs)| !theirs.iter().any(|c| named(o, c)));
        let rows: Vec<_> = each
            .into_iter()
            .flat_map(|(o, theirs)| theirs.into_iter().map(move |c| command(p, o, c)))
            .collect();
        self.more = rows.len().saturating_sub(SHOWN);
        self.rows.extend(rows.into_iter().take(SHOWN));
        self.headed = true;
    }
}

/// The other projects that have a command for a step.
pub fn others<'a>(all: &'a [Project], p: &Project) -> impl Iterator<Item = &'a Project> {
    let own = p.id;
    let others = all.iter().filter(move |o| o.id != own);
    others.filter(|o| o.commands.iter().any(eligible))
}

/// `others`, the ones that chains of `p` use already first, as what serves
/// one chain serves the next.
fn sorted<'a>(all: &'a [Project], p: &Project) -> Vec<&'a Project> {
    let mut others: Vec<&Project> = others(all, p).collect();
    let used = used(p);
    others.sort_by_key(|o| (!used.contains(&o.id), o.name.to_lowercase()));
    others
}

fn used(p: &Project) -> HashSet<ProjectId> {
    let live = p.commands.iter().filter(|c| !c.deleted);
    let chains = live.filter_map(|c| c.chain.as_ref());
    let commands = chains.flat_map(|c| c.commands());
    commands.filter_map(|c| c.project).collect()
}

/// The commands of `project` that fit `query`, those first that do by
/// their names. `whose` is what else each of them goes by.
fn found<'a>(project: &'a Project, query: &str, whose: &str) -> Vec<&'a Command> {
    let all = project.commands.iter().filter(|c| eligible(c));
    let fits = all.filter(|c| matches(query, &[&c.label, whose, &c.description]));
    let (mut named, rest): (Vec<_>, Vec<_>) =
        fits.partition(|c| matches(query, &[&c.label, whose]));
    named.extend(rest);
    named
}

/// The command `c` of `of`, for a chain of `p`.
fn command<'a>(p: &Project, of: &'a Project, c: &'a Command) -> Row<'a> {
    Row {
        title: &c.label,
        way: Way::Command,
        detail: String::new(),
        line: Some(&c.line),
        of: (of.id != p.id).then_some(of.name.as_str()),
        goes: Goes::Take(CommandRef::new(of.id, c.id, p.id)),
    }
}

fn project<'a>(p: &Project, other: &'a Project) -> Row<'a> {
    let commands = other.commands.iter().filter(|c| eligible(c)).count();
    let detail = match runs_in(other) {
        Some(_) => plural(commands as u64, "command", "commands"),
        None => "No folder here yet".into(),
    };
    let detail = match used(p).contains(&other.id) {
        true => format!("Used here  ·  {detail}"),
        false => detail,
    };
    Row {
        detail: format!("{detail}  ›"),
        ..way(&other.name, Way::On, Page::Of(other.id))
    }
}

fn way(title: &str, way: Way, to: Page) -> Row<'_> {
    Row {
        title,
        way,
        detail: match way {
            Way::On => "›".into(),
            _ => String::new(),
        },
        line: None,
        of: None,
        goes: Goes::To(to),
    }
}

/// Under this project's commands: the one the step has, where that is
/// another project's, and the way to the others.
fn end<'a>(
    (all, p): (&'a [Project], &'a Project),
    others: &[&'a Project],
    present: Option<CommandRef>,
) -> Vec<Row<'a>> {
    let present = present.and_then(|which| member(all, p, which));
    let present = present.filter(|f| f.elsewhere).map(|f| Row {
        way: Way::Present,
        ..command(p, f.project, f.command)
    });
    let on = match others {
        [] => None,
        [one] => Some(Page::Of(one.id)),
        _ => Some(Page::Others),
    };
    let on = on.map(|page| way(OTHERS, Way::On, page));
    present.into_iter().chain(on).collect()
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
