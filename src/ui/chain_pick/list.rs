//! What the menu for a step lists: this project's commands, the other
//! projects that have some, those of one of them, what the app does itself,
//! or what was typed for, here first and then in the others.

use super::Choices;
use super::built_in::{self, BUILT_IN};
use super::row::{Goes, Head, Page, Pick, Row, Way};
use crate::chain::{CommandRef, eligible, member, runs_in};
use crate::model::{Command, Project, ProjectId};
use crate::plain::caseless;
use crate::ui::command_search::matches;
use crate::ui::widgets::plural;
use std::collections::HashSet;

/// How many commands of other projects show at once for what is typed.
const SHOWN: usize = 30;

/// The way on to the other projects, and the head of what it leads to.
const OTHERS: &str = "From another project";

#[derive(Debug)]
pub struct List<'a> {
    /// The way back to the page before this one.
    pub back: Option<Row<'a>>,
    pub rows: Vec<Row<'a>>,
    /// Whether rows stand under what they are of.
    pub headed: bool,
    /// How many more were found than show.
    pub more: usize,
    /// What stays in sight under the rows.
    pub end: Vec<Row<'a>>,
}

impl<'a> List<'a> {
    /// For a step that does `present` now, on `page` or, once there is
    /// some, for `text`.
    pub fn new(from: Choices<'a>, page: Page, text: &str, present: Option<Pick>) -> List<'a> {
        let Choices { all, p, computers } = from;
        let query = caseless(text.trim());
        let others = sorted(all, p);
        // Without commands of its own, there is nothing to pass on the way.
        let first = match &others[..] {
            _ if p.commands.iter().any(eligible) => Page::Own,
            [] => Page::BuiltIn,
            [one] => Page::Of(one.id),
            _ => Page::Others,
        };
        let page = match page {
            Page::Own => first,
            // One that went meanwhile.
            Page::Of(id) if !others.iter().any(|o| o.id == id) => Page::Others,
            page => page,
        };
        let back = |title: &'a str, to: Page| (page != first).then(|| way(title, Way::Back, to));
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
                if !query.is_empty() {
                    let (built_in, by_name) = built_in::found(computers, &query);
                    // One that only other words lead to is a guess, which
                    // stands below what has the word in its name.
                    let (first, last) = match by_name {
                        true => (built_in, Vec::new()),
                        false => (Vec::new(), built_in),
                    };
                    list.add_built_in(first);
                    list.add_found(p, &others, &query);
                    list.add_built_in(last);
                }
            }
            Page::Others => {
                list.back = back(OTHERS, first);
                match query.is_empty() {
                    true => list.rows = others.iter().map(|o| project(p, o)).collect(),
                    false => list.add_found(p, &others, &query),
                }
            }
            Page::Of(id) => {
                if let Some(one) = others.iter().find(|o| o.id == id) {
                    // With one other project there is no list of them.
                    let from = match others.len() {
                        1 => first,
                        _ => Page::Others,
                    };
                    list.back = back(&one.name, from);
                    list.headed = list.back.is_none();
                    list.add(p, one, &query);
                }
            }
            Page::BuiltIn => {
                list.back = back(BUILT_IN, first);
                list.headed = true;
                list.rows = built_in::found(computers, &query).0;
            }
        }
        if page == first && query.is_empty() {
            list.end = end(from, (page, &others), present);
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

    /// `rows` of what the app does itself, all under one name.
    fn add_built_in(&mut self, rows: Vec<Row<'a>>) {
        self.rows.extend(rows.into_iter().map(|r| Row {
            head: Some((Head::BuiltIn, BUILT_IN)),
            ..r
        }));
        self.headed = true;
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
    let whose = (of.id != p.id).then_some(of.name.as_str());
    Row {
        title: c.label.as_str().into(),
        way: Way::Take,
        detail: String::new(),
        script: Some(&c.line),
        about: None,
        of: whose,
        head: whose.map(|name| (Head::Project(of.id), name)),
        goes: Goes::Take(Pick::Command(CommandRef::new(of.id, c.id, p.id))),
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
        title: title.into(),
        way,
        detail: match way {
            Way::On => "›".into(),
            _ => String::new(),
        },
        script: None,
        about: None,
        of: None,
        head: None,
        goes: Goes::To(to),
    }
}

/// Under the rows of the page that shows first: what the step does, where
/// that isn't one of them, and the ways on.
fn end<'a>(
    from: Choices<'a>,
    (page, others): (Page, &[&'a Project]),
    present: Option<Pick>,
) -> Vec<Row<'a>> {
    let present = match present {
        Some(Pick::Command(which)) => {
            let found = member(from.all, from.p, which).filter(|f| f.elsewhere);
            found.map(|f| command(from.p, f.project, f.command))
        }
        Some(built_in @ Pick::BuiltIn(..)) => {
            let mut rows = built_in::rows(from.computers).into_iter();
            rows.find(|r| r.goes == Goes::Take(built_in))
        }
        None => None,
    };
    let present = present.map(|row| Row {
        way: Way::Present,
        ..row
    });
    let projects = match others {
        [] => None,
        [one] => Some(Page::Of(one.id)),
        _ => Some(Page::Others),
    };
    let projects = projects.map(|to| (OTHERS, to));
    let ways = projects.into_iter().chain([(BUILT_IN, Page::BuiltIn)]);
    let ways = ways.filter(|(_, to)| *to != page);
    let ways = ways.map(|(title, to)| way(title, Way::On, to));
    let shown = |r: &Row| match page {
        Page::Own => true,
        // It is among the rows of that page.
        Page::Of(id) => r.head.map(|(head, _)| head) != Some(Head::Project(id)),
        Page::BuiltIn => r.of.is_some(),
        Page::Others => true,
    };
    present.filter(shown).into_iter().chain(ways).collect()
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
