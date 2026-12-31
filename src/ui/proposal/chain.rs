//! A proposed chain in its sheet: each step with when it runs, how often
//! and its command's text in full, then who it runs for, and which
//! commands it lets them run that they can't run by themselves. A change
//! first lists what it does to the steps, line by line.

use super::super::chain_remote::for_each;
use super::super::chain_view::{list, repeats};
use super::super::command_fields::step_rate;
use super::super::push_caution::push_cautions;
use super::super::widgets;
use super::command::runs_changed_for;
use super::item::Asked;
use super::options;
use super::parts::{changed, description, fact, inputs, part, runs_at};
use super::text;
use crate::chain::{
    Before, BuiltIn, Chain, CommandRef, Item, Repeat, Shown, Step, runs_in as folder_of,
};
use crate::command_inputs;
use crate::command_text::CommandText;
use crate::core::name_list;
use crate::model::{Command, InstanceId, Os, Project};
use crate::proposals::fold::Reader;
use crate::proposals::{self, Lets, ShownChain};
use egui::Ui;
use std::num::NonZeroU32;

/// A new chain, or the change to one when `shown` has what it is now.
pub fn chain(
    ui: &mut Ui,
    a: &Asked,
    p: &Project,
    (item, now): (&proposals::Item, Option<&Command>),
    shown: &proposals::Shown,
    c: &ShownChain,
) {
    let (before, after) = (shown.before.as_ref(), &shown.after);
    fact(ui, "Project", &p.name, false);
    part(ui, "Name", before.map(|b| b.label.as_str()), &after.label);
    options::facts(ui, a, item, now, shown);
    let was = before.map(|b| b.description.as_str());
    description(ui, a.from_name, was, &after.description);
    match &c.before {
        Some(before) if *before != c.after => {
            let more = format!(", {} before, {} after", counts(before), counts(&c.after));
            changed(ui, "Steps", &more);
            text::diff(ui, &text::diffed(ui, &listed(before), &listed(&c.after)));
            ui.add_space(4.0);
            widgets::muted(ui, "Every step as it would be");
        }
        Some(_) => {
            widgets::muted(ui, format!("Steps, unchanged, {}", counts(&c.after)));
        }
        None => {
            widgets::muted(ui, format!("What it runs, {}", counts(&c.after)));
        }
    }
    steps(ui, &c.after, &c.limits);
    let elsewhere = |(_, s): &(String, &Step<Shown>)| s.command.project.is_some();
    let rest = match c.after.numbered().iter().filter(|s| elsewhere(s)).count() {
        0 => "Runs in",
        n if n < c.after.len_steps() => "The other steps run in",
        // Which the steps are told, though none runs there.
        _ => "This chain's folder",
    };
    runs_at(ui, rest, (&p.name, folder_of(p)));
    if before.is_none() {
        options::runs_for(ui, a.from_name, item, true);
        options::runs(ui, a, item, true);
        lets_run(ui, a, &c.lets);
        return;
    }
    runs_for(ui, a, &c.lets);
    lets_run(ui, a, &c.lets);
    others_push(ui, a, p, (item, now), &c.lets);
}

/// Every step of `chain`, with its text and its command's rate limit.
pub fn steps(ui: &mut Ui, chain: &Chain<Shown>, limits: &[Option<NonZeroU32>]) {
    let mut limits = limits.iter().copied();
    let mut step = |ui: &mut Ui, number: &str, repeat: Option<Repeat>, c: &Shown| {
        step(ui, number, repeat, c, limits.next().flatten());
    };
    list(ui, &chain.steps, "", &mut step, &|ui, name| {
        // After the app's own word, as it may be another computer's.
        fact(ui, "Name", name, false);
    });
    ui.add_space(4.0);
}

fn step(ui: &mut Ui, number: &str, repeat: Option<Repeat>, c: &Shown, limit: Option<NonZeroU32>) {
    fact(ui, &format!("Step {number}"), &c.title(), false);
    let elsewhere = c.created_on != Os::current();
    if repeat.is_some() || elsewhere {
        ui.horizontal_wrapped(|ui| {
            repeats(ui, repeat);
            if elsewhere {
                widgets::small_muted(ui, format!("Made on {}", c.created_on.name()));
            }
        });
    }
    // The others run in the folder that is said after all of them.
    if let Some(project) = &c.project {
        runs_at(ui, "Runs in", (project, c.folder.as_deref()));
    }
    if let Some(n) = limit {
        widgets::small_muted(ui, step_rate(n));
    }
    // One that is gone: what is wrong is said under all of them.
    if c.line.is_empty() {
        return;
    }
    if c.built_in.is_some() {
        widgets::small_muted(ui, &c.line);
        return;
    }
    text::script(ui, &text::folded(ui, &c.line, Reader::Shell));
    if !command_inputs::inputs(&c.line).is_empty() {
        let text = CommandText::new(&c.label, &c.line).typed(c.input_types.clone());
        inputs(ui, None, &text, &[]);
    }
}

/// "5 steps and 2 groups"
fn counts(chain: &Chain<Shown>) -> String {
    let steps = widgets::plural(chain.len_steps() as u64, "step", "steps");
    match chain.group_names().len() as u64 {
        0 => steps,
        n => format!("{steps} and {}", widgets::plural(n, "group", "groups")),
    }
}

/// Who a chain that a change is to runs for, which stays so.
fn runs_for(ui: &mut Ui, a: &Asked, lets: &[Lets]) {
    let names: Vec<String> = lets.iter().map(|l| computer(a, l)).collect();
    fact(ui, "Runs for", &name_list(&names), false);
    if names.len() > 1 {
        let others = lets.iter().filter(|l| l.computer != a.from);
        let others: Vec<String> = others.map(|l| computer(a, l)).collect();
        widgets::caution(ui, &runs_changed_for(&others));
    }
}

/// The commands a chain lets each computer run that it can't run by
/// themselves.
fn lets_run(ui: &mut Ui, a: &Asked, lets: &[Lets]) {
    let each = lets.iter().map(|l| (computer(a, l), l.names.clone()));
    for text in for_each(each) {
        widgets::caution(ui, &text);
    }
}

/// Where a change has the chain run in another project for the first time:
/// which computers that run the chain, besides the one that proposes this,
/// may change files there. The sheet begins with what that one may.
fn others_push(
    ui: &mut Ui,
    a: &Asked,
    p: &Project,
    (item, now): (&proposals::Item, Option<&Command>),
    lets: &[Lets],
) {
    let ticked = lets.iter().map(|l| l.computer);
    let others: Vec<InstanceId> = ticked.filter(|id| *id != a.from).collect();
    let ran = now.and_then(|c| c.chain.as_ref());
    let ran: Vec<CommandRef> = ran.map(Chain::commands).unwrap_or_default();
    let mut projects = vec![p];
    let after = proposals::projects_run_in(a.of, item, &a.s.projects);
    let new = after
        .iter()
        .filter(|id| ran.iter().all(|c| c.of(p.id) != **id));
    projects.extend(
        new.filter(|id| **id != p.id)
            .filter_map(|id| a.s.project(*id)),
    );
    if projects.len() > 1 {
        push_cautions(ui, a.s, &projects, &others, "chain");
    }
}

fn computer(a: &Asked, l: &Lets) -> String {
    match a.s.peer(l.computer) {
        Some(peer) => peer.peer.name.clone(),
        None => "a computer no longer paired".into(),
    }
}

/// The steps as lines to compare, without their numbers: one that is put
/// in moves every number after it. The app's words come first on a line,
/// so that no name can pass for them, and a step's other project has a line
/// of its own for the same reason, as has whose changes it replaces.
fn listed(chain: &Chain<Shown>) -> String {
    let mut lines = Vec::new();
    add(&mut lines, &chain.steps, 0);
    lines.join("\n")
}

fn add(lines: &mut Vec<String>, items: &[Item<Shown>], depth: usize) {
    for (n, item) in items.iter().enumerate() {
        let (kind, name) = match item {
            Item::Step(s) => ("Step", &s.command.label),
            Item::Group(g) => ("Group", &g.name),
        };
        let mut words = vec![kind.to_string()];
        if n > 0 {
            words.push(lower(&item.when().said(Before::of(&items[..n]), depth > 0)));
        }
        words.extend(item.repeat().map(|r| lower(&r.said())));
        let indent = "    ".repeat(depth);
        lines.push(format!("{indent}{}: {name}", words.join(", ")));
        match item {
            Item::Step(s) => {
                let of = s.command.project.iter();
                lines.extend(of.map(|of| format!("{indent}    In the project: {of}")));
                let over = s.command.built_in.as_ref().and_then(BuiltIn::goes_over);
                lines.extend(over.map(|x| format!("{indent}    Replaces changes made on: {x}")));
            }
            Item::Group(g) => add(lines, &g.steps, depth + 1),
        }
    }
}

fn lower(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
#[path = "chain_tests.rs"]
mod tests;
