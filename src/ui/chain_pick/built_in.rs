//! The steps that the app does itself, as the menu for a step lists them:
//! those on this computer, then for each paired one those with it.

use super::row::{Goes, Head, Pick, Row, Way};
use crate::chain::{BuiltIn, Task, With};
use crate::ui::command_search::matches;

/// What the way to them is called, and the head of what it leads to.
pub const BUILT_IN: &str = "Built-in commands";

/// What stands over those that need no other computer.
const HERE: &str = "This computer";

/// Other words that people look for one by.
fn also(task: Task) -> &'static str {
    match task {
        Task::PushFiles => "sync send upload copy transfer mirror deploy",
        Task::PullFiles => "sync get fetch download copy transfer mirror",
        Task::CompareProject => "sync diff differences check same",
        Task::TransferStatus => "sync diff differences check same direction",
        Task::Environment => "system os version versions tools node rust shell memory disk info",
        Task::Backup => "save export configuration settings",
        Task::Unknown => "",
    }
}

/// All of them.
pub fn rows(computers: &[With]) -> Vec<Row<'_>> {
    let here = Task::ALONE.into_iter().map(|task| row(task, None));
    let with = computers
        .iter()
        .flat_map(|w| Task::WITH_A_COMPUTER.into_iter().map(|t| row(t, Some(w))));
    here.chain(with).collect()
}

/// Those that fit `query`, first the ones that do by name, and whether any
/// does.
pub fn found<'a>(computers: &'a [With], query: &str) -> (Vec<Row<'a>>, bool) {
    let by_name = |r: &Row| matches(query, &[&r.title]);
    let (mut named, mut rest): (Vec<_>, Vec<_>) = rows(computers).into_iter().partition(by_name);
    // From how such a word begins on, or two letters would find most.
    let other = |task, typed: &str| also(task).split(' ').any(|word| word.starts_with(typed));
    rest.retain(|r| match r.goes {
        Goes::Take(Pick::BuiltIn(task, _)) => {
            let mut typed = query.split_whitespace();
            typed.all(|typed| other(task, typed) || matches(typed, &[&r.title]))
        }
        _ => false,
    });
    let any = !named.is_empty();
    named.extend(rest);
    (named, any)
}

fn row(task: Task, with: Option<&With>) -> Row<'_> {
    let b = BuiltIn {
        with: with.cloned(),
        ..BuiltIn::alone(task)
    };
    Row {
        title: b.title().into(),
        way: Way::Take,
        detail: String::new(),
        script: None,
        about: Some(b.about()),
        of: None,
        head: Some(match with {
            Some(w) => (Head::Computer(w.id), &w.name),
            None => (Head::Here, HERE),
        }),
        goes: Goes::Take(Pick::BuiltIn(task, with.map(|w| w.id))),
    }
}

/// Why nothing of what the app does itself fits `query`, where that is
/// something it has as a command and not as a step.
pub fn why_not(query: &str) -> Option<&'static str> {
    let asked = |word: &str| query.len() > 2 && word.starts_with(query);
    asked("restore").then_some("Restore can't be a step, as it closes the app.")
}
