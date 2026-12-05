//! What the checks for changes found (`core::watch`), drawn: the star at the
//! top of a project, the line above its transfer buttons and the button by
//! the list's heading that checks them all. `changes_words` says what was
//! found; Settings has the rest.

use super::App;
use super::changes_words::{advice, summary};
use super::theme::Palette;
use super::widgets::{self, ago};
use crate::core::{Action, Checked, UiState, how_often};
use crate::model::Project;
use crate::transfer::check::Found;
use crate::transfer::projects::now_ms;
use egui::{Button, Label, Response, RichText, Spinner, TextWrapMode, Ui, WidgetInfo, WidgetType};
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
            format!("Starred: checked for changes {often}. Click to stop checking it."),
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
    let r = widgets::frameless(ui, Button::new(text)).on_hover_text(tip);
    // A toggle, so screen readers say whether it is on.
    r.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, starred, "Star"));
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
            let r =
                widgets::quiet(ui, &format!("☆ {ask}"), Some(pal.route)).on_hover_text(format!(
                    "Starred projects are checked {}, and the list marks those with changes.",
                    how_often(w.every_min)
                ));
            r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &ask));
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
            if let Some(c) = checked {
                when(ui, c, w.every_min);
            }
            if s.changes.checking == Some(p.id) {
                ui.add(Spinner::new().size(12.0));
                ui.add(Label::new(small_muted("Checking…", &pal)).extend());
            } else if check_now(ui, online, name).clicked() {
                self.act(Action::CheckChanges(Some(p.id)));
            }
        });
        true
    }

    /// Checks every starred project now: a button by the list's heading
    /// while any has a star, a spinner while a check runs. Muted, so it
    /// doesn't read as part of the Sort and Select buttons.
    pub(super) fn check_all_button(&mut self, ui: &mut Ui, s: &UiState) {
        let w = &s.me.watch;
        let any = w.starred.iter().any(|id| s.project(*id).is_some());
        let Some(peer) = s.selected_peer.and_then(|id| s.peer(id)) else {
            return;
        };
        if !(w.on && any) {
            return;
        }
        let pal = Palette::of(ui.ctx());
        let name = &peer.peer.name;
        if let Some(id) = s.changes.checking {
            let what = s.project(id).map_or("a project", |p| p.name.as_str());
            let r = ui
                .add(Spinner::new().size(13.0))
                .on_hover_text(format!("Checking {what} for changes with {name}…"));
            r.widget_info(|| {
                WidgetInfo::labeled(WidgetType::ProgressIndicator, true, "Checking for changes")
            });
            return;
        }
        let icon = RichText::new("↻").size(15.0).color(pal.muted());
        let r = widgets::frameless_if(ui, peer.online, Button::new(icon))
            .on_hover_text(format!(
                "Check the starred projects for changes with {name} now."
            ))
            .on_disabled_hover_text(offline(name));
        let online = peer.online;
        r.widget_info(|| {
            WidgetInfo::labeled(WidgetType::Button, online, "Check starred projects now")
        });
        if r.clicked() {
            self.act(Action::CheckChanges(None));
        }
    }
}

// The time and the button never wrap inside: a long sentence before them
// moves them whole to the next line.

/// "Checked 3 min ago", or "Tried" when the copies couldn't be compared,
/// which says on hover when checks run.
fn when(ui: &mut Ui, c: &Checked, every_min: u32) {
    // Keeps the age right while nothing else moves.
    ui.ctx().request_repaint_after(Duration::from_secs(30));
    let pal = Palette::of(ui.ctx());
    let verb = if c.found.is_ok() { "Checked" } else { "Tried" };
    let text = small_muted(&format!("{verb} {}", ago(now_ms(), c.at_ms)), &pal);
    ui.add(Label::new(text).extend()).on_hover_text(format!(
        "Starred projects are checked {}, when this window comes forward and after each \
         transfer. Settings changes how often.",
        how_often(every_min)
    ));
}

fn check_now(ui: &mut Ui, online: bool, peer: &str) -> Response {
    let pal = Palette::of(ui.ctx());
    let text = RichText::new("Check now").color(pal.route);
    let button = Button::new(text).wrap_mode(TextWrapMode::Extend);
    widgets::frameless_if(ui, online, button).on_disabled_hover_text(offline(peer))
}

fn offline(peer: &str) -> String {
    format!(
        "{peer} is offline. Once Project Transfer is open there, starred projects are checked again."
    )
}

fn small_muted(text: &str, pal: &Palette) -> RichText {
    RichText::new(text).small().color(pal.muted())
}
