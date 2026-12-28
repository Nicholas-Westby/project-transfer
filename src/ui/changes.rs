//! What the checks for changes found (`core::watch`), drawn: the star at the
//! top of a project, the line above its transfer buttons and the button by
//! the list's heading that checks them all. `changes_words` says what was
//! found; Settings has the rest.

use super::App;
use super::changes_words::{advice, next_check, summary, told};
use super::focus;
use super::links;
use super::pair_again;
use super::rows;
use super::said;
use super::theme::Palette;
use super::tips::Tips as _;
use super::widgets::{self, ago};
use crate::core::{Action, Checked, PeerView, UiState, how_often};
use crate::model::Project;
use crate::transfer::check::Found;
use crate::transfer::projects::now_ms;
use egui::{Button, Label, Response, RichText, Role, TextWrapMode, Ui, WidgetInfo};
use std::time::Duration;

/// The star at the top of a project, while checks are on. Returns whether
/// it was clicked.
pub(super) fn star(ui: &mut Ui, s: &UiState, p: &Project) -> bool {
    let w = &s.me.watch;
    if !w.on {
        return false;
    }
    let pal = Palette::of(ui.ctx());
    let starred = w.starred.contains(&p.id);
    let often = how_often(w.every_min);
    let group = w.shown_group;
    let (icon, color, tip) = if starred {
        (
            "★",
            pal.changed,
            match group {
                true => format!(
                    "Starred: checked for changes {often}, also while another group shows. \
                     Click or press Enter to take the star away."
                ),
                false => format!(
                    "Starred: checked for changes {often}. Click or press Enter to stop checking it."
                ),
            },
        )
    } else {
        (
            "☆",
            pal.muted(),
            match group {
                true => format!(
                    "Star to have this project checked for changes {often} while another group \
                     shows too."
                ),
                false => format!(
                    "Star to check this project for changes {often}. The list marks it when \
                     either computer has changes."
                ),
            },
        )
    };
    let text = RichText::new(icon).size(17.0).color(color);
    let r = links::frameless_icon_if(ui, true, Button::new(text)).tip(tip);
    // A toggle, so screen readers say whether it is on.
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, starred, "Star"));
    super::tour::mark(ui, super::tour::Target::Star, &r);
    r.clicked()
}

impl App {
    /// What the last check of `p` found, above the transfer buttons, with
    /// a way to check again. A project without a star gets nothing, or,
    /// while no project has one, a way to star it. Returns whether it drew
    /// anything.
    pub(super) fn changes_line(&mut self, ui: &mut Ui, s: &UiState, p: &Project) -> bool {
        let w = &s.me.watch;
        let (Some(peer), true) = (s.selected_peer.and_then(|id| s.peer(id)), w.on) else {
            return false;
        };
        let (name, online) = (peer.peer.name.as_str(), peer.online);
        let pal = Palette::of(ui.ctx());
        if !s.me.checks(p.id) {
            if !w.starred.is_empty() {
                return false;
            }
            let ask = format!("Star to check this project for changes with {name}");
            let r = widgets::quiet(ui, &format!("☆ {ask}"), Some(pal.route)).tip(format!(
                "Starred projects are checked {}, and the list marks those with changes.",
                how_often(w.every_min)
            ));
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &ask));
            if r.clicked() {
                self.act(Action::Star(p.id, true));
            }
            return true;
        }
        let checked = s.changes.checked.get(&p.id);
        ui.horizontal_wrapped(|ui| {
            match checked.map(|c| &c.found) {
                None => {
                    widgets::muted(ui, "Not checked for changes yet.");
                }
                Some(Ok(Found::Same)) => {
                    ui.label(RichText::new("✓").color(pal.added));
                    widgets::muted(ui, summary(&Found::Same, name));
                }
                Some(Ok(found)) => {
                    widgets::dot(ui, pal.changed);
                    // The cards under this say what can go which way.
                    let cards = checked.is_some_and(|c| c.list.recorded);
                    let way = advice(found, name, peer.peer.granted).filter(|_| !cards);
                    let way = way.map(|a| format!(" {a}"));
                    let said = checked.map(|c| told(c, found, name)).unwrap_or_default();
                    let text = said + &way.unwrap_or_default();
                    let text = RichText::new(text).color(pal.ink);
                    let wraps = widgets::text_width(ui, text.clone()) > ui.available_width();
                    ui.add(Label::new(text).wrap());
                    // On its last line, what lights Check now up would
                    // touch the line over it.
                    if wraps {
                        ui.end_row();
                    }
                }
                Some(Err(why)) => {
                    widgets::dot(ui, pal.removed);
                    let text = format!("Couldn't check for changes. {why}");
                    ui.add(Label::new(RichText::new(text).color(pal.ink)).wrap());
                }
            }
            let checking = s.changes.checking == Some(p.id);
            if let Some(c) = checked {
                // Offline, the next check waits for the other computer.
                // Beside Checking…, it would read as the one under way.
                let next_ms = s.changes.next_ms.filter(|_| online && !checking);
                when(ui, c, next_ms, w.every_min);
            }
            if checking {
                said::spinner(ui, SPINNER, "Working");
                ui.add(Label::new(small_muted(CHECKING, &pal)).extend());
            } else {
                links::room(ui);
                rows::room_for(ui, widgets::text_width(ui, CHECK_NOW));
            }
            let now = (!checking).then_some(|ui: &mut Ui| check_now(ui, peer));
            if focus::comes_back(ui, "check now", now).is_some_and(|r| r.clicked()) {
                self.act(Action::CheckChanges(Some(p.id)));
            }
        });
        true
    }
}

pub(super) const CHECK_NOW: &str = "Check now";
const CHECKING: &str = "Checking…";
const SPINNER: f32 = 12.0;
/// The time at its widest. Checks are at most a day apart, so the age
/// beside a next check stays in hours.
const WIDEST: &str = "Checked 23 hours ago, next check in under a minute";

/// "Checked 3 min ago, next check in 12 min", or "Tried" when the copies
/// couldn't be compared, which says on hover when checks run. A next check
/// already due shows nothing: one is about to start or waits for a
/// transfer.
fn when(ui: &mut Ui, c: &Checked, next_ms: Option<i64>, every_min: u32) {
    // Keeps the age and the next check right while nothing else moves.
    ui.ctx().request_repaint_after(Duration::from_secs(30));
    let pal = Palette::of(ui.ctx());
    let now = now_ms();
    let verb = if c.found.is_ok() { "Checked" } else { "Tried" };
    let mut text = format!("{verb} {}", ago(now, c.at_ms));
    if let Some(next) = next_ms.filter(|next| *next > now) {
        text = format!("{text}, {}", next_check(now, next));
    }
    make_room(ui, &pal);
    let label = Label::new(small_muted(&text, &pal));
    let fits = widgets::text_width(ui, small_muted(&text, &pal)) <= ui.max_rect().width();
    let label = match fits {
        true => label.extend(),
        false => label.wrap(),
    };
    ui.add(label).tip(format!(
        "Projects are checked {}, when this window comes forward and after each transfer. \
             Settings changes how often and which.",
        how_often(every_min)
    ));
}

/// Starts the next line unless the time and the button after it fit on
/// this one at their widest, so a long sentence before them moves them
/// there together, and the line keeps its shape, with the transfer
/// buttons under it, while the next check comes and goes, the age grows
/// or a check runs.
fn make_room(ui: &mut Ui, pal: &Palette) {
    let gap = ui.spacing().item_spacing.x;
    let spinner = gap + SPINNER + gap + widgets::text_width(ui, small_muted(CHECKING, pal));
    // Frameless, so no padding, but room for its backdrop.
    let button = links::gap(ui) + widgets::text_width(ui, CHECK_NOW);
    let needs = widgets::text_width(ui, small_muted(WIDEST, pal)) + button.max(spinner);
    if ui.available_size_before_wrap().x < needs {
        // As high as this row, as wrapping makes it, so the two line up.
        let height = ui.cursor().height();
        ui.end_row();
        ui.set_row_height(height);
    }
}

fn check_now(ui: &mut Ui, peer: &PeerView) -> Response {
    let pal = Palette::of(ui.ctx());
    let text = RichText::new(CHECK_NOW).color(pal.route);
    let button = Button::new(text).wrap_mode(TextWrapMode::Extend);
    let why = pair_again::out_of_reach(peer, CHECKED_AGAIN);
    widgets::frameless_if(ui, peer.online, button).off(why)
}

const CHECKED_AGAIN: &str = "Once Project Transfer is open there, projects are checked again.";

fn small_muted(text: &str, pal: &Palette) -> RichText {
    RichText::new(text).small().color(pal.muted())
}
