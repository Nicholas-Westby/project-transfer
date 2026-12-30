//! One set of details, with the other items still named in order. Fold
//! the old one and open the new one together on the next frame, so moving
//! between them never draws two sets of controls, even for a frame.

use super::super::theme::Palette;
use super::super::{marks, said, scroll_reveal, widgets};
use super::accept::{Stop, pressed, settled};
use super::item::{self, Asked};
use super::review::Review;
use super::{Seen, parts};
use crate::proposals::{Decision, Item, State};
use egui::{Atom, Button, Id, IdSalt, Rangef, Response, RichText, Ui, Vec2, vec2};

/// Where Accept all goes among the items, for the second it waits while
/// none is open.
const FOLDED: usize = usize::MAX;

#[derive(Default)]
pub(super) struct Batch {
    pub picked: Option<(usize, Decision)>,
    /// What keeps each waiting item from being accepted now.
    pub stops: Vec<Option<Stop>>,
    /// Why accepting everything still waiting would accept what nobody
    /// here has read, or can't be done.
    pub missing: Option<String>,
    /// Why the last item waiting can't be decided at all: it is folded.
    pub folded: Option<String>,
    /// The heading of the item that is open, and from where to where all
    /// of that item goes.
    open: Option<(Id, Rangef)>,
    /// The number of the item that has yet to show for a second, and
    /// whether some of it shows.
    settling: Option<(usize, bool)>,
}

impl Batch {
    /// What stands over Accept all: why it is off, and then that it is on,
    /// so that it stays where it is as its second ends. Over the Accept of
    /// one item only what it waits for out of sight.
    pub fn over_all(&self) -> Option<String> {
        if self.missing.is_some() {
            return self.missing.clone();
        }
        let one = self.stops.len() < 2;
        let settling = self.stops.contains(&Some(Stop::Settling));
        Some(match self.settling {
            Some((_, false)) if one => {
                "Accept turns on once what it accepts has shown for a second.".into()
            }
            _ if one => return None,
            Some((at, _)) => {
                format!("Accept all turns on once item {at} has shown for a second.")
            }
            None if settling => "Accept all turns on after this has shown for a second.".into(),
            None => "You have reviewed every item that waits.".into(),
        })
    }

    /// Has the open item come into view with what decides it, as the
    /// keyboard comes to its heading. That is the item's own buttons, or
    /// what ends at `end`.
    pub fn show_open(&self, ui: &Ui, end: Option<f32>) {
        if let Some((heading, item)) = self.open {
            let whole = Rangef::new(item.min, end.unwrap_or(item.max));
            scroll_reveal::along(ui, heading, whole);
        }
    }
}

pub(super) fn show(ui: &mut Ui, a: &Asked, seen: &mut Seen) -> Batch {
    let items = &a.of.items;
    let mut result = Batch::default();
    let first = || {
        let waiting = |i: &Item| i.state.waiting();
        items
            .iter()
            .position(|i| waiting(i) && i.problem.is_some())
            .or_else(|| items.iter().position(waiting))
    };
    let open = *seen.expanded.entry(a.id).or_insert_with(first);
    let mut toggle = None;
    let mut missing = Vec::new();
    let mut blocked = Vec::new();
    for (at, item) in items.iter().enumerate() {
        ui.push_id(at, |ui| {
            let focus = seen.focus == Some((a.id, at));
            let expanded = open == Some(at);
            let title = item::heading_of(a.s, item);
            let review = Review::new(a, seen, at, item);
            let reviewed = review.reviewed(a, seen, at);
            let why = review.blocked(a, seen, at);
            let mut over = None;
            if items.len() == 1 {
                parts::heading(ui, &title, focus);
            } else {
                let revised = seen.revisions.contains_key(&(a.id, at));
                let status = match item.state {
                    State::Accepted { .. } | State::Applied => "Accepted",
                    State::Rejected => "Rejected",
                    State::Withdrawn => "Withdrawn",
                    State::TurnedAway => "Turned away",
                    State::Waiting if item.problem.is_some() => "Needs attention",
                    State::Waiting if review.cannot.is_some() || review.taken.is_some() => {
                        "Needs attention"
                    }
                    State::Waiting if expanded => "Reviewing",
                    State::Waiting if why.is_some() => "Needs attention",
                    State::Waiting if !reviewed => "Unreviewed",
                    State::Waiting if revised => "Revised",
                    State::Waiting => "Viewed",
                };
                let (r, pressed) = heading(ui, at, &title, status, expanded, focus);
                if pressed {
                    toggle = Some(at);
                }
                over = Some(r);
            }
            if expanded {
                let card = item::card(ui, a, seen, at, item, review);
                let whole = |r: Response| (r.id, Rangef::new(r.rect.top(), card.bottom));
                result.open = over.map(whole);
                result.picked = card.decided.map(|d| (at, d));
                if card.stop == Some(Stop::Settling) {
                    result.settling = Some((at + 1, card.in_sight));
                }
                if item.state.waiting() {
                    if matches!(card.stop, Some(Stop::Cannot(_))) {
                        blocked.push(at + 1);
                    }
                    result.stops.push(card.stop);
                }
            } else if item.state.waiting() {
                match why {
                    Some(_) => blocked.push(at + 1),
                    None if !reviewed => missing.push(at + 1),
                    None => {}
                }
                result.stops.push(why.map(Stop::Cannot));
            }
        });
    }
    seen.focus = None;
    if let Some(at) = toggle {
        seen.expanded.insert(a.id, (open != Some(at)).then_some(at));
        seen.focus = Some((a.id, at));
        seen.unshown();
        ui.ctx().request_repaint();
    }
    let waits: Vec<usize> = { items.iter().enumerate() }
        .filter(|(_, i)| i.state.waiting())
        .map(|(at, _)| at)
        .collect();
    let shows = open.is_some_and(|at| waits.contains(&at));
    if let [last] = waits[..]
        && !shows
    {
        // One button decides it, and it would do so out of sight.
        result.folded = Some(format!("Open item {} to decide it.", last + 1));
    }
    if waits.len() > 1 && !shows && !settled(ui, a, seen, FOLDED, 0, true) {
        // Accept all moved as the last open one folded.
        result.stops.push(Some(Stop::Settling));
    }
    result.missing = result.folded.clone().or_else(|| match waits.len() {
        // What keeps the only one stands in it.
        0 | 1 => None,
        _ => needs(&blocked, &missing, open.map(|at| at + 1)),
    });
    result
}

/// What Accept all waits for: items that can't be accepted, then those
/// nobody here has read. The item `open` says why itself.
fn needs(blocked: &[usize], unread: &[usize], open: Option<usize>) -> Option<String> {
    let list = |all: &[usize]| {
        let all: Vec<String> = all.iter().map(usize::to_string).collect();
        crate::core::name_list(&all)
    };
    Some(match (blocked, unread) {
        ([], []) => return None,
        ([], [one]) => format!("Review item {one} before accepting all."),
        ([], more) => format!("Review items {} before accepting all.", list(more)),
        ([one], _) if open == Some(*one) => {
            format!("Item {one} can't be accepted as it is. Decide each item on its own.")
        }
        ([one], _) => format!(
            "Item {one} can't be accepted as it is. Open it to see why, or decide each item on \
             its own."
        ),
        (more, _) => format!(
            "Items {} can't be accepted as they are. Open them to see why, or decide each item \
             on its own.",
            list(more)
        ),
    })
}

/// A heading a screen reader can jump to and a button that says whether
/// it is open. Its number tells two commands of the same name apart. With
/// whether it was pressed.
fn heading(
    ui: &mut Ui,
    at: usize,
    title: &str,
    status: &str,
    open: bool,
    focus: bool,
) -> (Response, bool) {
    let pal = Palette::of(ui.ctx());
    let color = match status {
        "Accepted" => pal.added,
        "Rejected" | "Needs attention" => pal.removed,
        "Reviewing" => pal.route,
        _ => pal.muted(),
    };
    let name = format!("{}. {title}", at + 1);
    let mark = IdSalt::new("details");
    let row = ui.scope(|ui| {
        let arrow = Atom::custom(mark, Vec2::splat(10.0));
        let state = RichText::new(status).color(color);
        Button::new((arrow, RichText::new(&name).strong(), Atom::grow(), state))
            .min_size(vec2(ui.available_width(), 32.0))
            .wrap()
            .atom_ui(ui)
    });
    said::heading(ui, &row.response, title, 2);
    if let Some(at) = row.inner.rect(mark) {
        widgets::chevron(ui, at.center(), open, pal.muted());
    }
    let r = said::named(row.inner.response, &format!("{name}, {status}"));
    said::expanded(&r, open);
    if open {
        marks::bar(ui, r.rect);
    }
    if focus {
        r.request_focus();
        scroll_reveal::again(ui, r.id);
    }
    let asked = said::expansion(ui.ctx(), r.id).map(|show| show != open);
    let pressed = asked.unwrap_or_else(|| pressed(&r));
    (r, pressed)
}
