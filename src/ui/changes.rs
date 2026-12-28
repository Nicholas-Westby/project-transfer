//! What the checks for changes found (`core::watch`), drawn: the star at the
//! top of a project, the line above its transfer buttons and the button by
//! the list's heading that checks them all. `changes_words` says what was
//! found; Settings has the rest.

use super::App;
use super::changes_words::{advice, next_check, summary};
use super::links;
use super::pair_again;
use super::said;
use super::theme::Palette;
use super::tips::Tips as _;
use super::widgets::{self, ago};
use crate::core::{Action, Checked, PeerView, UiState, how_often};
use crate::model::Project;
use crate::transfer::check::Found;
use crate::transfer::projects::now_ms;
use egui::{Button, Label, Response, RichText, Role, Spinner, TextWrapMode, Ui, WidgetInfo};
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
    let (icon, color, tip) = if starred {
        (
            "★",
            pal.changed,
            format!(
                "Starred: checked for changes {often}. Click or press Enter to stop checking it."
            ),
        )
    } else {
        (
            "☆",
            pal.muted(),
            format!(
                "Star to check this project for changes {often}. The list marks it when either \
                 computer has changes."
            ),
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
        if !w.starred.contains(&p.id) {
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
                    let way = advice(found, name, peer.peer.granted).map(|a| format!(" {a}"));
                    let text = summary(found, name) + &way.unwrap_or_default();
                    ui.add(Label::new(RichText::new(text).color(pal.ink)).wrap());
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
            } else if check_now(ui, peer).clicked() {
                self.act(Action::CheckChanges(Some(p.id)));
            }
        });
        true
    }

    /// Checks every starred project now: a button by the list's heading
    /// while any has a star, a spinner while a check runs. Muted, so it
    /// doesn't read as part of the Sort and Select buttons.
    pub(super) fn check_all_button(&mut self, ui: &mut Ui, s: &UiState) {
        let Some(peer) = s.selected_peer.and_then(|id| s.peer(id)) else {
            return;
        };
        if !checks_show(s) {
            return;
        }
        let pal = Palette::of(ui.ctx());
        let name = &peer.peer.name;
        if let Some(id) = s.changes.checking {
            let what = s.project(id).map_or("a project", |p| p.name.as_str());
            let r = ui
                .add(Spinner::new().size(13.0))
                .tip(format!("Checking {what} for changes with {name}…"));
            r.widget_info(|| {
                WidgetInfo::labeled(Role::ProgressIndicator, true, "Checking for changes")
            });
            return;
        }
        let icon = RichText::new("↻").size(15.0).color(pal.muted());
        let r = links::frameless_icon_if(ui, peer.online, Button::new(icon))
            .tip(format!(
                "Check the starred projects for changes with {name} now."
            ))
            .off(pair_again::out_of_reach(peer, CHECKED_AGAIN));
        let online = peer.online;
        r.widget_info(|| WidgetInfo::labeled(Role::Button, online, "Check starred projects now"));
        if r.clicked() {
            self.act(Action::CheckChanges(None));
        }
    }
}

const CHECK_NOW: &str = "Check now";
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
    ui.add(Label::new(small_muted(&text, &pal)).extend())
        .tip(format!(
            "Starred projects are checked {}, when this window comes forward and after each \
             transfer. Settings changes how often.",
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
    links::room(ui);
    let pal = Palette::of(ui.ctx());
    let text = RichText::new(CHECK_NOW).color(pal.route);
    let button = Button::new(text).wrap_mode(TextWrapMode::Extend);
    let why = pair_again::out_of_reach(peer, CHECKED_AGAIN);
    widgets::frameless_if(ui, peer.online, button).off(why)
}

const CHECKED_AGAIN: &str =
    "Once Project Transfer is open there, starred projects are checked again.";

fn small_muted(text: &str, pal: &Palette) -> RichText {
    RichText::new(text).small().color(pal.muted())
}

/// Whether the list's heading has the button that checks starred projects.
pub(super) fn checks_show(s: &UiState) -> bool {
    let w = &s.me.watch;
    let peer = s.selected_peer.and_then(|id| s.peer(id));
    peer.is_some() && w.on && w.starred.iter().any(|id| s.project(*id).is_some())
}
