//! A proposed command in its sheet: a new one, a change to one with what
//! it is now beside it, or one to delete, then where it runs and for whom.

use super::super::chain_reaches::{deletion_reaches, edit_reaches};
use super::super::{between, widgets};
use super::item::Asked;
use super::options;
use super::parts::{changed, description, fact, inputs, part, runs_in, theirs};
use super::text::{self, lines_said};
use crate::command_text::Local;
use crate::core::{UiState, name_list};
use crate::model::{Command, InstanceId, Project};
use crate::proposals::fold::{Reader, lines};
use crate::proposals::{Change, Item, NewCommand, Shown, command};
use crate::secrets::SecretId;
use egui::Ui;

/// A new command.
pub fn new(ui: &mut Ui, a: &Asked, p: &Project, item: &Item, n: &NewCommand, shown: &Shown) {
    fact(ui, "Project", &p.name, false);
    part(ui, "Name", None, &n.label);
    options::facts(ui, a, item, None, shown);
    description(ui, a.from_name, None, &n.description);
    let lines_now = lines_said(lines(&n.line));
    widgets::muted(ui, format!("Command text, {lines_now}"));
    text::script(ui, &text::folded(ui, &n.line, Reader::Shell));
    inputs(ui, None, &shown.after, &shown.gone);
    runs_in(ui, p);
    options::runs_for(ui, a.from_name, item, false);
    options::runs(ui, a, item, false);
    options::secrets_left_out(ui, a, &shown.after);
}

/// Environment for `p`: nothing of it is the other computer's to choose.
pub fn environment(ui: &mut Ui, a: &Asked, p: &Project, item: &Item, shown: &Shown) {
    fact(ui, "Project", &p.name, false);
    options::facts(ui, a, item, None, shown);
    widgets::muted(ui, crate::remote_commands::ENVIRONMENT_DESCRIPTION);
    options::runs_for(ui, a.from_name, item, false);
    options::runs(ui, a, item, false);
    widgets::small_muted(ui, crate::ui::grant_words::ENVIRONMENT_GIVES);
}

/// The change `c` to one, with what it is now beside it.
pub fn change(ui: &mut Ui, a: &Asked, p: &Project, item: &Item, c: &Change, shown: &Shown) {
    let Some(now) = command(&a.s.projects, item, c.command) else {
        return;
    };
    if now.linked_to.is_some() {
        widgets::caution(
            ui,
            "This edit also updates the shared script and its links. Other projects pause remote runs of changed scripts until reviewed.",
        );
    }
    let before = shown.before.clone().unwrap_or_else(|| now.text());
    let after = &shown.after;
    let review = "Review how it uses them and what it might print.";
    if let Some(gets) = kept_values(a.s, &after.local) {
        let caution = format!("The revised script can use {gets}. {review}");
        widgets::caution(ui, &caution);
    }
    if let Some(links) = kept_in_links(a.s, p, now) {
        let caution = format!("The commands linked to it give it more: {links}. {review}");
        widgets::caution(ui, &caution);
    }
    fact(ui, "Project", &p.name, false);
    part(ui, "Name", Some(&before.label), &after.label);
    options::facts(ui, a, item, Some(now), shown);
    let (was, will) = (&before.description, &after.description);
    description(ui, a.from_name, Some(was), will);
    let (n, m) = (lines(&before.line), lines(&after.line));
    match before.line == after.line {
        true => {
            widgets::muted(ui, format!("Command text, unchanged, {}", lines_said(n)));
            text::script(ui, &text::folded(ui, &after.line, Reader::Shell));
        }
        false => {
            let more = format!(", {} before and {} after", lines_said(n), lines_said(m));
            changed(ui, "Command text", &more);
            text::diff(ui, &text::diffed(ui, &before.line, &after.line));
        }
    }
    inputs(ui, Some(&before), after, &shown.gone);
    runs_in(ui, p);
    let ticked = now
        .remote
        .as_ref()
        .map(|r| r.computers.clone())
        .unwrap_or_default();
    let named = |id: &InstanceId| match a.s.peer(*id) {
        Some(peer) => peer.peer.name.clone(),
        None => "a computer no longer paired".into(),
    };
    let names: Vec<String> = ticked.iter().map(named).collect();
    fact(ui, "Runs for", &name_list(&names), false);
    if before.line != after.line {
        options::secrets_left_out(ui, a, after);
    }
    let others: Vec<String> = ticked
        .iter()
        .filter(|id| **id != a.from)
        .map(named)
        .collect();
    if !others.is_empty() {
        widgets::caution(ui, &runs_changed_for(&others));
    }
    let edited = |project: &Project, x: &Command| project.id == p.id && x.id == now.id;
    if let Some(chains) = edit_reaches(a.s, p.id, edited) {
        widgets::caution(ui, &chains);
    }
}

/// What this computer gives a script that nobody is asked for: the shared
/// secrets by name, and values saved for the command alone.
fn kept_values(s: &UiState, local: &Local) -> Option<String> {
    let gets = |id: &SecretId| s.secrets.iter().find(|secret| secret.id == *id);
    let mut all: Vec<String> = local
        .secrets
        .iter()
        .filter_map(gets)
        .map(|s| s.name.clone())
        .collect();
    let shared = match all.len() {
        0 => "",
        1 => "the shared secret ",
        _ => "the shared secrets ",
    };
    if !local.values.is_empty() {
        all.push("saved values on this computer".into());
    }
    (!all.is_empty()).then(|| format!("{shared}{}", name_list(&all)))
}

/// What the other commands linked to the shared script of `now`, one of
/// `at`, give it where they are.
fn kept_in_links(s: &UiState, at: &Project, now: &Command) -> Option<String> {
    let key = now.linked_to?;
    let mut gives = Vec::new();
    for p in &s.projects {
        let other = |c: &&Command| (p.id, c.id) != (at.id, now.id);
        let linked = p.commands.iter().filter(|c| c.linked_to == Some(key));
        for c in linked.filter(|c| !c.deleted).filter(other) {
            if let Some(gets) = kept_values(s, &c.local()) {
                gives.push(format!("in {}, {gets}", widgets::code(&p.name)));
            }
        }
    }
    (!gives.is_empty()).then(|| gives.join("; "))
}

/// That accepting a change reaches the other computers, `names`, that run
/// the command or the chain.
pub fn runs_changed_for(names: &[String]) -> String {
    let it = match names.len() {
        1 => "that computer",
        _ => "those computers",
    };
    format!(
        "It also runs for {}. If you accept, it runs as changed for {it} too.",
        name_list(names)
    )
}

/// What deleting the command or the chain `c` takes away.
pub fn deletion(ui: &mut Ui, s: &UiState, p: &Project, c: &Command, shown: &Shown) {
    let current = &shown.after;
    fact(ui, "Project", &p.name, false);
    let what = match c.chain.is_some() {
        true => "Chain to delete",
        false => "Command to delete",
    };
    part(ui, what, None, &current.label);
    if !current.description.is_empty() {
        theirs(ui, "Current description", |ui| {
            ui.label(&current.description);
        });
    }
    if let Some(chain) = &shown.chain {
        widgets::muted(ui, "Its steps now");
        super::chain::steps(ui, &chain.after, &[]);
    } else if crate::remote_commands::builtin(c).is_none() {
        widgets::muted(ui, "Current command text");
        text::script(ui, &text::folded(ui, &current.line, Reader::Shell));
        inputs(ui, None, current, &[]);
    } else if let Some(ends) = between::here(s, c) {
        widgets::muted(ui, "Built in");
        between::line(ui, &ends);
    }
    if let Some(remote) = &c.remote {
        let names: Vec<_> = remote
            .computers
            .iter()
            .map(|id| {
                s.peer(*id).map_or_else(
                    || "a computer no longer paired".into(),
                    |p| p.peer.name.clone(),
                )
            })
            .collect();
        if !names.is_empty() {
            fact(ui, "Loses access", &name_list(&names), false);
        }
    }
    let what = match c.chain.is_some() {
        true => "This deletes the chain for everyone. The commands it runs stay.",
        false => {
            "This deletes the command from this project for everyone. Project files stay on disk."
        }
    };
    widgets::caution(ui, what);
    if let Some(chains) = deletion_reaches(s, p.id, c.id) {
        widgets::caution(ui, &chains);
    }
}
