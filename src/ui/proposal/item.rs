//! One item of a proposal in its sheet: what it would add or change, in
//! full, where it would run and for whom, and the other computer's note in
//! a frame that says whose words they are. While more than one item waits
//! it has Reject and Accept of its own. Its heading takes the keyboard,
//! and nothing else, so the keyboard can be put on it after a decision.

use super::super::preview_view::ticks;
use super::super::said;
use super::super::theme::Palette;
use super::accept::{Stop, accept};
use super::parts::{pull_files, theirs};
use super::seen::{Seen, looks};
use super::words;
use crate::core::UiState;
use crate::model::InstanceId;
use crate::proposals::{
    Decision, Item, ProposalId, Received, State, What, command, command_name, offered, shown,
};
use egui::{Label, RichText, Ui};

/// What every item of a proposal shares.
pub struct Asked<'a> {
    pub s: &'a UiState,
    pub of: &'a Received,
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
        What::New(_) | What::NewChain(_) => format!("{name} in {project}"),
        What::Delete { .. } => format!("the deletion of {name} in {project}"),
        What::Change(_) | What::ChangeChain(_) => format!("the change to {name} in {project}"),
        What::PullFiles | What::PushFiles | What::Groups(_) => format!("{name} for {project}"),
    }
}

/// "New command: Lint in garden-planner": each item's apart from the
/// others', as the keyboard stops on it.
fn heading_of(s: &UiState, item: &Item) -> String {
    let (name, project) = names(s, item);
    match &item.what {
        What::New(_) => format!("New command: {name} in {project}"),
        What::NewChain(_) => format!("New chain: {name} in {project}"),
        What::Delete { .. } => format!("Delete {name} from {project}"),
        What::Change(_) | What::ChangeChain(_) => format!("Change to {name} in {project}"),
        What::PullFiles | What::PushFiles | What::Groups(_) => format!("{name} for {project}"),
    }
}

/// Draws `item`, the one at `at`.
pub fn card(ui: &mut Ui, a: &Asked, seen: &mut Seen, at: usize, item: &Item) -> Card {
    let s = a.s;
    let project = s.projects.iter().find(|p| p.id == item.project);
    let about = about(s, item);
    super::parts::heading(ui, &heading_of(s, item), seen.focus == Some((a.id, at)));
    ui.add_space(2.0);
    decided(ui, a, item);
    let key = (a.id, at);
    if !item.state.waiting() && !super::revise::details(ui, seen, key, &about) {
        ui.separator();
        return Card {
            decided: None,
            stop: None,
        };
    }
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
    let shown = shown(a.of, at, &s.projects, &s.me.input_types);
    let change = match &item.what {
        What::Change(c) => Some(c.command),
        What::ChangeChain(c) => Some(c.command),
        _ => None,
    };
    let mut cannot = match (project, &item.what, &shown) {
        (None, _, _) => Some("Its project is gone from this computer. Reject it.".to_string()),
        (Some(_), What::Delete { command: id, .. }, _)
            if item.state.waiting() && offered(&s.projects, item, *id, a.from).is_none() =>
        {
            Some(
                "This command is gone or no longer offered to that computer. Reject the deletion."
                    .into(),
            )
        }
        (Some(_), What::Change(_) | What::ChangeChain(_), None) => {
            Some("The command it changes is gone from this computer. Reject it.".to_string())
        }
        (_, _, Some(_))
            if item.state.waiting()
                && change.is_some_and(|id| offered(&s.projects, item, id, a.from).is_none()) =>
        {
            Some("This command is no longer offered to that computer. Reject the change.".into())
        }
        (_, _, Some(sh)) => sh.unacceptable(),
        _ => None,
    };
    let mut hash = shown.as_ref().map(|s| &s.hash);
    let first = shown.as_ref().and_then(|s| s.chain.as_ref()?.first.clone());
    let mut first = first.map(|name| format!("This chain runs `{name}`. Accept that one first."));
    let layout;
    match (project, &item.what, &shown) {
        (Some(_), What::Groups(plan), _) => {
            if item.state.waiting() {
                match crate::proposals::groups::review(a.of, at, &s.projects, &s.me) {
                    Ok(review) => {
                        layout = review;
                        hash = Some(&layout.hash);
                        first.clone_from(&layout.first);
                        super::parts::groups(ui, a.from_name, &layout.lines);
                    }
                    // What it asked for still shows, beside why it can't be.
                    Err(why) => {
                        super::parts::groups(ui, a.from_name, &plan.requested());
                        cannot = Some(why);
                    }
                }
            } else {
                super::parts::groups(ui, a.from_name, &plan.requested());
            }
        }
        (Some(p), What::New(n), Some(sh)) => super::command::new(ui, a, p, n, sh),
        (Some(p), What::Change(c), Some(sh)) => super::command::change(ui, a, p, item, c, sh),
        (Some(p), What::NewChain(_) | What::ChangeChain(_), Some(sh)) => {
            if change
                .and_then(|id| command(&s.projects, item, id))
                .is_some_and(|c| c.linked_to.is_some())
            {
                super::super::widgets::caution(
                    ui,
                    "Saving updates this chain in every linked project. Remote runs in those projects pause if the steps change.",
                );
            }
            if let Some(steps) = &sh.chain {
                super::chain::chain(ui, a, p, sh, steps);
            }
        }
        (Some(p), What::Delete { command: id, .. }, Some(sh)) => {
            if let Some(c) = command(&s.projects, item, *id) {
                super::command::deletion(ui, s, p, c, sh);
            }
        }
        (Some(p), What::PullFiles, _) => pull_files(ui, a.from_name, p),
        (Some(p), What::PushFiles, _) => super::parts::push_files(ui, a.from_name, p),
        _ => {}
    }
    if item.state.waiting()
        && let Some(sh) = &shown
    {
        let why = super::revise::editor(ui, a, seen, at, item, sh);
        cannot = cannot.or(why);
    }
    if let Some(why) = &cannot {
        let r = ui.add(Label::new(ticks(why, Palette::of(ui.ctx()).removed)).wrap());
        said::label(&r, why);
    }
    let mut stop = match (cannot.take(), first) {
        (Some(why), _) => Some(Stop::Cannot(why)),
        (None, Some(why)) if a.own_buttons => {
            ui.add(Label::new(ticks(&why, Palette::of(ui.ctx()).muted())).wrap());
            Some(Stop::Later(why))
        }
        _ => None,
    };
    if !matches!(stop, Some(Stop::Cannot(_))) && item.state.waiting() {
        // Its second starts once someone can see it: not before the window
        // comes to the front.
        let looks = looks(hash, project, seen.revisions.get(&key));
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
        true => buttons(ui, a, at, item, &about, stop.as_ref(), seen),
        false => None,
    };
    ui.add_space(6.0);
    ui.separator();
    Card { decided, stop }
}

/// What became of an item decided already, in words and its colour.
fn decided(ui: &mut Ui, a: &Asked, item: &Item) {
    let (name, project) = names(a.s, item);
    let kind = item.kind();
    let Some(text) = words::decided(item.state, kind, &name, &project, a.from_name) else {
        return;
    };
    let mut text = text;
    if let State::Accepted { command } = item.state
        && !matches!(item.what, What::Delete { .. } | What::Groups(_))
        && let Some(c) = crate::proposals::command(&a.s.projects, item, command)
        && (c.label != name
            || !crate::remote_commands::ticked(c, a.from)
            || crate::remote_commands::gated(c))
    {
        // Pull files and Push files run nothing: they transfer.
        let files = matches!(item.what, What::PushFiles | What::PullFiles);
        let who = if !crate::remote_commands::ticked(c, a.from) {
            "cannot run it directly"
        } else if crate::remote_commands::gated(c) && files {
            "needs your approval for each transfer"
        } else if crate::remote_commands::gated(c) {
            "can request a run with your approval"
        } else {
            "can run it directly"
        };
        text = format!(
            "Accepted and saved as {} in {project}. {} {who}.",
            c.label, a.from_name
        );
    }
    let pal = Palette::of(ui.ctx());
    let color = match item.state {
        State::Accepted { .. } | State::GroupsAccepted => pal.added,
        State::Rejected => pal.removed,
        _ => pal.muted(),
    };
    ui.add(Label::new(RichText::new(text).strong().color(color)).wrap());
}

/// What the button that accepts `item` says, when that deletes something.
pub fn deletes(s: &UiState, item: &Item) -> Option<&'static str> {
    let What::Delete { command: id, .. } = &item.what else {
        return None;
    };
    let chain = command(&s.projects, item, *id).is_some_and(|c| c.chain.is_some());
    Some(match chain {
        true => "Delete chain",
        false => "Delete command",
    })
}

/// Reject and Accept for this item alone, named after it.
fn buttons(
    ui: &mut Ui,
    a: &Asked,
    at: usize,
    item: &Item,
    name: &str,
    stop: Option<&Stop>,
    seen: &Seen,
) -> Option<Decision> {
    let s = a.s;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let reject = said::named(ui.button("Reject"), &format!("Reject {name}"));
        if reject.clicked() {
            return Some(Decision::Reject);
        }
        let (words, label) = match (&item.what, deletes(s, item)) {
            (_, Some(delete)) => (
                delete,
                format!("{delete} {}", command_name(item, &s.projects)),
            ),
            (What::PushFiles, _) => ("Allow Push files", format!("Allow {name}")),
            _ => ("Accept", format!("Accept {name}")),
        };
        if accept(ui, words, &label, false, stop) {
            return Some(seen.decision(a.of, at, s));
        }
        None
    })
    .inner
}
