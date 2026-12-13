//! One item of a proposal in its sheet: what it would add or change, in
//! full, where it would run and for whom, and the other computer's note in
//! a frame that says whose words they are. While more than one item waits
//! it has Reject and Accept of its own. Its heading takes the keyboard,
//! and nothing else, so the keyboard can be put on it after a decision.

use super::super::preview_view::ticks;
use super::super::theme::{Palette, decor, semibold};
use super::super::{said, widgets};
use super::accept::{Stop, accept};
use super::parts::{changed, description, fact, inputs, part, pull_files, runs_in, theirs};
use super::seen::{Seen, looks};
use super::text::{self, lines_said};
use super::words;
use crate::core::{UiState, name_list};
use crate::model::{InstanceId, Project};
use crate::proposals::fold::{Reader, lines};
use crate::proposals::{
    Change, Decision, Item, NewCommand, ProposalId, Shown, State, What, command, command_name,
    shown,
};
use egui::{FontId, Label, RichText, Sense, Stroke, Ui};

/// What every item of a proposal shares.
pub struct Asked<'a> {
    pub s: &'a UiState,
    pub id: ProposalId,
    pub from: InstanceId,
    pub from_name: &'a str,
    /// More than one item waits, so each has buttons of its own.
    pub own_buttons: bool,
    /// The window's clock, in seconds.
    pub now: f64,
    /// Whether the window is in front, where its user can see the sheet.
    pub in_front: bool,
}

/// What an item came to this frame.
pub struct Card {
    pub decided: Option<Decision>,
    /// What keeps it from being accepted now, while it waits.
    pub stop: Option<Stop>,
}

/// The name of the command an item is about, and of its project.
fn names(s: &UiState, item: &Item) -> (String, String) {
    let name = command_name(item, &s.projects);
    let project = s.projects.iter().find(|p| p.id == item.project);
    let in_project = project.map_or("a project that is gone", |p| p.name.as_str());
    (name, in_project.to_string())
}

/// "Lint in garden-planner", "the change to Deploy in garden-planner".
pub fn about(s: &UiState, item: &Item) -> String {
    let (name, project) = names(s, item);
    match &item.what {
        What::New(_) => format!("{name} in {project}"),
        What::Delete { .. } => format!("the deletion of {name} in {project}"),
        What::Change(_) => format!("the change to {name} in {project}"),
        What::PullFiles | What::PushFiles => format!("{name} for {project}"),
    }
}

/// "New command: Lint in garden-planner": each item's apart from the
/// others', as the keyboard stops on it.
fn heading_of(s: &UiState, item: &Item) -> String {
    let (name, project) = names(s, item);
    match &item.what {
        What::New(_) => format!("New command: {name} in {project}"),
        What::Delete { .. } => format!("Delete {name} from {project}"),
        What::Change(_) => format!("Change to {name} in {project}"),
        What::PullFiles | What::PushFiles => format!("{name} for {project}"),
    }
}

/// Draws `item`, the one at `at`.
pub fn card(ui: &mut Ui, a: &Asked, seen: &mut Seen, at: usize, item: &Item) -> Card {
    let s = a.s;
    let project = s.projects.iter().find(|p| p.id == item.project);
    let about = about(s, item);
    heading(ui, &heading_of(s, item), seen.focus == Some((a.id, at)));
    ui.add_space(2.0);
    decided(ui, a, item);
    if !item.note.is_empty() {
        theirs(ui, &format!("Note from {}", a.from_name), |ui| {
            let ink = Palette::of(ui.ctx()).ink;
            ui.add(Label::new(RichText::new(&item.note).color(ink)).wrap());
        });
    }
    if let Some(problem) = &item.problem {
        let r = ui.add(Label::new(ticks(problem, Palette::of(ui.ctx()).removed)).wrap());
        said::error(ui, &r);
    }
    let shown = shown(item, &s.projects, &s.me.input_types);
    let mut cannot = match (project, &item.what, &shown) {
        (None, _, _) => Some("Its project is gone from this computer. Reject it.".to_string()),
        (Some(_), What::Delete { command: id, .. }, _)
            if item.state.waiting()
                && !command(&s.projects, item, *id)
                    .is_some_and(|c| crate::remote_commands::allowed(c, a.from)) =>
        {
            Some(
                "This command is gone or no longer offered to that computer. Reject the deletion."
                    .into(),
            )
        }
        (Some(_), What::Change(_), None) => {
            Some("The command it changes is gone from this computer. Reject it.".to_string())
        }
        (_, _, Some(sh)) => sh.unacceptable(),
        _ => None,
    };
    match (project, &item.what, &shown) {
        (Some(p), What::New(n), Some(sh)) => new(ui, a, p, n, sh),
        (Some(p), What::Change(c), Some(sh)) => change(ui, a, p, item, c, sh),
        (Some(p), What::Delete { command: id, .. }, Some(sh)) => {
            if let Some(c) = command(&s.projects, item, *id) {
                super::parts::deletion(ui, s, p, c, &sh.after);
            }
        }
        (Some(p), What::PullFiles, _) => pull_files(ui, a.from_name, p),
        (Some(p), What::PushFiles, _) => super::parts::push_files(ui, a.from_name, p),
        _ => {}
    }
    if let Some(why) = &cannot {
        let r = ui.add(Label::new(ticks(why, Palette::of(ui.ctx()).removed)).wrap());
        said::label(&r, why);
    }
    let mut stop = cannot.take().map(Stop::Cannot);
    if stop.is_none() && item.state.waiting() {
        // Its second starts once someone can see it: not before the window
        // comes to the front.
        let looks = looks(item, shown.as_ref(), project);
        match a.in_front {
            false => stop = Some(Stop::Settling),
            true => {
                if let Err(left) = seen.settled((a.id, at), looks, a.now) {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_secs_f64(left));
                    stop = Some(Stop::Settling);
                }
            }
        }
    }
    let decided = match a.own_buttons && item.state.waiting() {
        true => buttons(ui, s, item, &about, stop.as_ref()),
        false => None,
    };
    ui.add_space(6.0);
    ui.separator();
    Card { decided, stop }
}

/// A part's heading that takes the keyboard and does nothing with it, so
/// that after a decision the keyboard goes on to the next item, on
/// nothing a key would press. Ringed while it has the keyboard, as a
/// label shows no focus of its own.
fn heading(ui: &mut Ui, text: &str, focus: bool) {
    let under = decor::reserve(ui);
    let words = RichText::new(text).font(FontId::new(15.0, semibold()));
    let r = ui.add(Label::new(words).sense(Sense::focusable_noninteractive()));
    said::heading(ui, &r, text, 2);
    decor::heading(ui, under, r.rect);
    if focus {
        r.request_focus();
    }
    if r.has_focus() {
        let ring = Stroke::new(1.5, Palette::of(ui.ctx()).ink);
        let radius = super::super::theme::form(ui.ctx()).radius;
        ui.painter()
            .rect_stroke(r.rect.expand(3.0), radius, ring, egui::StrokeKind::Outside);
    }
}

/// What became of an item decided already, in words and its colour.
fn decided(ui: &mut Ui, a: &Asked, item: &Item) {
    let (name, project) = names(a.s, item);
    let kind = item.kind();
    let Some(text) = words::decided(item.state, kind, &name, &project, a.from_name) else {
        return;
    };
    let pal = Palette::of(ui.ctx());
    let color = match item.state {
        State::Accepted { .. } => pal.added,
        State::Rejected => pal.removed,
        _ => pal.muted(),
    };
    ui.add(Label::new(RichText::new(text).strong().color(color)).wrap());
}

fn new(ui: &mut Ui, a: &Asked, p: &Project, n: &NewCommand, shown: &Shown) {
    fact(ui, "Project", &p.name, false);
    part(ui, "Name", None, &n.label);
    description(ui, a.from_name, None, &n.description);
    let lines_now = lines_said(lines(&n.line));
    widgets::muted(ui, format!("Command text, {lines_now}"));
    text::script(ui, &text::folded(ui, &n.line, Reader::Shell));
    inputs(ui, None, &shown.after, &shown.gone);
    runs_in(ui, p);
    fact(ui, "Runs for", a.from_name, false);
    widgets::caution(
        ui,
        &format!(
            "If you accept, this command runs on this computer whenever {} or a program on it \
             asks. It stays on this computer: transfers don't send it.",
            a.from_name
        ),
    );
}

fn change(ui: &mut Ui, a: &Asked, p: &Project, item: &Item, c: &Change, shown: &Shown) {
    let Some(now) = command(&a.s.projects, item, c.command) else {
        return;
    };
    let before = shown.before.clone().unwrap_or_else(|| now.text());
    let after = &shown.after;
    fact(ui, "Project", &p.name, false);
    part(ui, "Name", Some(&before.label), &after.label);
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
    let others: Vec<String> = ticked
        .iter()
        .filter(|id| **id != a.from)
        .map(named)
        .collect();
    if !others.is_empty() {
        let it = match others.len() {
            1 => "that computer",
            _ => "those computers",
        };
        widgets::caution(
            ui,
            &format!(
                "It also runs for {}. If you accept, it runs as changed for {it} too.",
                name_list(&others)
            ),
        );
    }
}

/// Reject and Accept for this item alone, named after it.
fn buttons(
    ui: &mut Ui,
    s: &UiState,
    item: &Item,
    name: &str,
    stop: Option<&Stop>,
) -> Option<Decision> {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let reject = said::named(ui.button("Reject"), &format!("Reject {name}"));
        if reject.clicked() {
            return Some(Decision::Reject);
        }
        let (words, label) = match item.what {
            What::Delete { .. } => (
                "Delete command",
                format!("Delete command {}", command_name(item, &s.projects)),
            ),
            What::PushFiles => ("Allow Push files", format!("Allow {name}")),
            _ => ("Accept", format!("Accept {name}")),
        };
        if accept(ui, words, &label, false, stop) {
            let shown = shown(item, &s.projects, &s.me.input_types);
            let shown = shown.map(|s| s.hash).unwrap_or_default();
            return Some(Decision::Accept { shown });
        }
        None
    })
    .inner
}
