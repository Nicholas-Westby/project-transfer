//! One item of a proposal in its sheet: what it would add or change, in
//! full, where it would run and for whom, and why the other computer asks,
//! in a frame that says whose words they are. While more than one item waits
//! it has Reject and Accept of its own. Its heading is in `batch`.

use super::super::preview_view::ticks;
use super::super::scroll::LINE;
use super::super::theme::Palette;
use super::super::{said, widgets};
use super::accept::{Stop, accept, pressed, settled};
use super::parts::pull_files;
use super::review::Review;
use super::seen::Seen;
use super::told::{decided, why};
use super::words;
use crate::core::UiState;
use crate::model::InstanceId;
use crate::proposals::{Decision, Item, ProposalId, Received, What, command, command_name};
use egui::{Id, Label, Rangef, Ui, UiBuilder};

/// What every item of a proposal shares.
pub struct Asked<'a> {
    pub s: &'a UiState,
    pub picker: &'a dyn super::super::FolderPicker,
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
    /// Where the last of it ends, its buttons if it has any.
    pub bottom: f32,
    /// Whether some of what it says is on the window.
    pub in_sight: bool,
}

/// The name of the command an item is about, and of its project. Both are
/// the project's for an item that is one.
pub fn names(s: &UiState, item: &Item) -> (String, String) {
    let name = command_name(item, &s.projects);
    if matches!(item.what, What::Project(_)) {
        return (name.clone(), name);
    }
    let project = s.projects.iter().find(|p| p.id == item.project);
    let in_project = project.map_or("a project that is gone", |p| p.name.as_str());
    (name, in_project.to_string())
}

/// "Lint in garden-planner", "the change to Deploy in garden-planner".
pub fn about(s: &UiState, item: &Item) -> String {
    let (name, project) = names(s, item);
    match &item.what {
        What::Project(e) if e.create => format!("the new project {name}"),
        What::Project(_) => format!("the changes to project {name}"),
        What::New(_) | What::NewChain(_) => format!("{name} in {project}"),
        What::Delete { .. } => format!("the deletion of {name} in {project}"),
        What::Change(_) | What::ChangeChain(_) => format!("the change to {name} in {project}"),
        What::PullFiles
        | What::PushFiles
        | What::Environment
        | What::Groups(_)
        | What::Ignores(_) => format!("{name} for {project}"),
    }
}

/// "New command: Lint in garden-planner": each item's apart from the
/// others', as the keyboard stops on it.
pub fn heading_of(s: &UiState, item: &Item) -> String {
    let (name, project) = names(s, item);
    match &item.what {
        What::Project(e) if e.create => format!("New project: {name}"),
        What::Project(_) => format!("Changes to project {name}"),
        What::New(_) => format!("New command: {name} in {project}"),
        What::NewChain(_) => format!("New chain: {name} in {project}"),
        What::Delete { .. } => format!("Delete {name} from {project}"),
        What::Change(_) | What::ChangeChain(_) => format!("Change to {name} in {project}"),
        What::PullFiles
        | What::PushFiles
        | What::Environment
        | What::Groups(_)
        | What::Ignores(_) => format!("{name} for {project}"),
    }
}

/// Draws `item`, the one at `at`.
pub fn card(
    ui: &mut Ui,
    a: &Asked,
    seen: &mut Seen,
    at: usize,
    item: &Item,
    review: Review<'_>,
) -> Card {
    let s = a.s;
    let project = review.project;
    let about = about(s, item);
    let top = ui.cursor().top();
    ui.add_space(2.0);
    decided(ui, a, item);
    why(ui, a, item);
    let chosen = seen.folders.get(&(a.id, at));
    let past = |p: &&String| chosen.is_some_and(|c| c.answers(p));
    if let Some(problem) = item.problem.as_ref().filter(|p| !past(p)) {
        let r = ui.add(Label::new(ticks(problem, Palette::of(ui.ctx()).removed)).wrap());
        said::error(ui, &r);
    }
    let mut cannot = review.cannot.clone();
    match (project, &item.what, &review.shown) {
        (_, What::Project(edit), _) if item.state.waiting() => {
            if super::project::show(ui, a, at, (item, edit), project, seen) {
                cannot = Some("Look over the folder you chose.".into());
                seen.unshown();
            }
        }
        (Some(_), What::Groups(plan), _) => match &review.layout {
            Some(layout) => super::parts::groups(ui, a.from_name, &layout.lines),
            None => super::parts::groups(ui, a.from_name, &plan.requested()),
        },
        (Some(p), What::Ignores(_), _) => {
            if let Some(rules) = &review.rules {
                super::rules::rules(ui, a, seen, at, p, rules);
            }
        }
        (Some(p), What::New(n), Some(sh)) => super::command::new(ui, a, p, item, n, sh),
        (Some(p), What::Change(c), Some(sh)) => super::command::change(ui, a, p, item, c, sh),
        (Some(p), What::NewChain(_) | What::ChangeChain(_), Some(sh)) => {
            if review
                .change
                .and_then(|id| command(&s.projects, item, id))
                .is_some_and(|c| c.linked_to.is_some())
            {
                widgets::caution(
                    ui,
                    "Saving updates this chain in every linked project. Remote runs in those projects pause if the steps change.",
                );
            }
            if let Some(steps) = &sh.chain {
                let now = review.change.and_then(|id| command(&s.projects, item, id));
                super::chain::chain(ui, a, p, (item, now), sh, steps);
            }
        }
        (Some(p), What::Delete { command: id, .. }, Some(sh)) => {
            if let Some(c) = command(&s.projects, item, *id) {
                super::command::deletion(ui, s, p, c, sh);
            }
        }
        (Some(p), What::PullFiles, _) => pull_files(ui, a.from_name, p),
        (Some(p), What::PushFiles, _) => super::parts::push_files(ui, a.from_name, p),
        (Some(p), What::Environment, Some(sh)) => {
            super::command::environment(ui, a, p, item, sh);
        }
        _ => {}
    }
    // A revision changes nothing about what is gone.
    if item.state.waiting()
        && cannot.is_none()
        && let Some(sh) = &review.shown
    {
        let why = super::revise::editor(ui, a, seen, at, item, sh);
        cannot = review.taken.clone().or(why);
    }
    if let Some(why) = &cannot {
        let pal = Palette::of(ui.ctx());
        let color = match review.lacks_folder {
            true => pal.muted(),
            false => pal.removed,
        };
        let r = ui.add(Label::new(ticks(why, color)).wrap());
        said::label(&r, why);
    }
    let mut stop = match (cannot.take(), review.waits()) {
        (Some(why), _) => Some(Stop::Cannot(why)),
        (None, Some(why)) if a.own_buttons => {
            ui.add(Label::new(ticks(&why, Palette::of(ui.ctx()).muted())).wrap());
            Some(Stop::Later(why))
        }
        _ => None,
    };
    let in_sight = in_sight(ui, Rangef::new(top, ui.min_rect().bottom()));
    if !matches!(stop, Some(Stop::Cannot(_))) && item.state.waiting() {
        let looks = review.looks(a, seen, at);
        match settled(ui, a, seen, at, looks, in_sight) {
            true => {
                seen.reviewed.insert((a.id, at), looks);
            }
            false => stop = Some(Stop::Settling),
        }
    }
    if item.state.waiting() {
        let draft = seen.reasons.entry((a.id, at)).or_default();
        words::reason_field(ui, a.from_name, &about, draft);
    } else if !item.rejection_reason.is_empty() {
        widgets::muted(ui, format!("You wrote “{}”", item.rejection_reason));
    }
    let decided = match a.own_buttons && item.state.waiting() {
        // An id of their own: a reason that comes to show above them
        // leaves the keyboard where it is.
        true => {
            let known = UiBuilder::new().scope_id(Id::unique(("decide", a.id, at)));
            let add = |ui: &mut Ui| buttons(ui, a, at, item, &about, stop.as_ref(), seen);
            ui.scope_builder(known, add).inner
        }
        false => None,
    };
    let bottom = ui.min_rect().bottom();
    ui.add_space(6.0);
    ui.separator();
    Card {
        decided,
        stop,
        bottom,
        in_sight,
    }
}

/// Whether two lines or more of what is at `text` show, or all of it.
fn in_sight(ui: &Ui, text: Rangef) -> bool {
    let shows = ui.clip_rect().y_range().intersection(text).span();
    shows >= text.span().min(2.0 * LINE)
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
        if pressed(&reject) {
            return Some(seen.reject(a.id, at));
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
