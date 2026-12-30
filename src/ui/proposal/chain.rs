//! A proposed chain in its sheet: each step with when it runs, how often
//! and its command's text in full, then who it runs for, and which
//! commands it lets them run that they can't run by themselves. A change
//! first lists what it does to the steps, line by line.

use super::super::chain_remote::for_each;
use super::super::chain_view::{list, repeats};
use super::super::command_fields::step_rate;
use super::super::widgets;
use super::command::runs_changed_for;
use super::item::Asked;
use super::parts::{changed, description, fact, inputs, part, runs_in};
use super::text;
use crate::chain::{Before, Chain, Item, Repeat, Shown};
use crate::command_inputs;
use crate::command_text::CommandText;
use crate::core::name_list;
use crate::model::{Os, Project};
use crate::proposals::fold::Reader;
use crate::proposals::{self, Lets, ShownChain};
use egui::Ui;
use std::num::NonZeroU32;

/// A new chain, or the change to one when `shown` has what it is now.
pub fn chain(ui: &mut Ui, a: &Asked, p: &Project, shown: &proposals::Shown, c: &ShownChain) {
    let (before, after) = (shown.before.as_ref(), &shown.after);
    fact(ui, "Project", &p.name, false);
    part(ui, "Name", before.map(|b| b.label.as_str()), &after.label);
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
    runs_in(ui, p);
    runs_for(ui, a, before.is_some(), &c.lets);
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
    if let Some(project) = &c.project {
        // Of a chain that is here already: no proposal can name one.
        match &c.folder {
            Some(at) => fact(ui, "Runs in", &widgets::display_path(at), true),
            None => fact(ui, "Of the project", project, false),
        }
    }
    if let Some(n) = limit {
        widgets::small_muted(ui, step_rate(n));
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

fn runs_for(ui: &mut Ui, a: &Asked, is_change: bool, lets: &[Lets]) {
    let name = |l: &Lets| match a.s.peer(l.computer) {
        Some(peer) => peer.peer.name.clone(),
        None => "a computer no longer paired".into(),
    };
    let names: Vec<String> = lets.iter().map(name).collect();
    fact(ui, "Runs for", &name_list(&names), false);
    if !is_change {
        widgets::caution(
            ui,
            &format!(
                "As proposed, this chain runs on this computer whenever {0} or a program on \
                 it asks. {0} can see visible scripts and read all output. The chain stays \
                 on this computer: transfers don't send it.",
                a.from_name
            ),
        );
    } else if names.len() > 1 {
        let others = lets.iter().filter(|l| l.computer != a.from).map(name);
        let others: Vec<String> = others.collect();
        widgets::caution(ui, &runs_changed_for(&others));
    }
    let each = lets.iter().map(|l| (name(l), l.names.clone()));
    for text in for_each(each) {
        widgets::caution(ui, &text);
    }
}

/// The steps as lines to compare, without their numbers: one that is put
/// in moves every number after it. The app's words come first on a line,
/// so that no name can pass for them.
fn listed(chain: &Chain<Shown>) -> String {
    let mut lines = Vec::new();
    add(&mut lines, &chain.steps, 0);
    lines.join("\n")
}

fn add(lines: &mut Vec<String>, items: &[Item<Shown>], depth: usize) {
    for (n, item) in items.iter().enumerate() {
        let (kind, name) = match item {
            Item::Step(s) => ("Step", s.command.title()),
            Item::Group(g) => ("Group", g.name.clone()),
        };
        let mut words = vec![kind.to_string()];
        if n > 0 {
            words.push(lower(&item.when().said(Before::of(&items[..n]), depth > 0)));
        }
        words.extend(item.repeat().map(|r| lower(&r.said())));
        let indent = "    ".repeat(depth);
        lines.push(format!("{indent}{}: {name}", words.join(", ")));
        if let Item::Group(g) = item {
            add(lines, &g.steps, depth + 1);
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
