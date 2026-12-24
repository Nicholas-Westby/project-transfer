//! Messages wait by Activity. An arrival never raises a sheet, moves
//! focus or adds the sender's text to the activity log.
use super::proposal::pressed;
use super::theme::Palette;
use super::{App, Sheet, arrows, dialogs, focus, links, marks, rows, said, theme};
use super::{tick_mark, widgets};
use crate::core::{Action, UiState};
use crate::model::Sounds;
use crate::notifications::{Kind, Preferences, Received, Sound};
use crate::transfer::projects::now_ms;
use egui::{Frame, Label, Margin, Response, RichText, Ui};

impl App {
    /// Returns whether the latest notification occupies the activity line.
    pub(super) fn notification_button(&mut self, ui: &mut Ui, s: &UiState) -> bool {
        let Some(latest) = s.notifications.first() else {
            return false;
        };
        let pal = Palette::of(ui.ctx());
        let urgent = s.notifications.iter().any(|n| n.note.kind == Kind::Urgent);
        let suffix = if urgent { " · Urgent" } else { "" };
        let title = format!("Notifications ({}){suffix}", s.notifications.len());
        let color = if urgent { pal.changed } else { pal.route };
        if ui.button(RichText::new(title).color(color)).clicked() {
            self.view.sheet = Sheet::Notifications;
        }
        if self.view.activity_open || s.activity.last().is_some_and(|l| l.at_ms > latest.at_ms) {
            return false;
        }
        links::room(ui);
        let summary = format!(
            "{} from {} · {}",
            latest.note.kind.label(),
            latest.name,
            latest.note.subject
        );
        let r = ui
            .horizontal(|ui| ui.add(Label::new(summary).truncate()))
            .inner;
        said::polite(ui, &r);
        true
    }

    pub(super) fn notifications_sheet(&mut self, ui: &Ui, s: &UiState) {
        if s.notifications.is_empty() {
            self.view.sheet = Sheet::None;
            return;
        }
        let r = dialogs::sheet(ui, "notifications", 540., true, |ui| {
            // With the keyboard on it: Enter pressed twice on the button that
            // opens this must not dismiss a message unread. That button goes
            // with the last message, and the keyboard from here to the
            // project shown.
            dialogs::sheet_title_unasked(ui, "Notifications");
            widgets::small_muted(
                ui,
                "The latest 50 messages from paired computers stay here until you dismiss them or quit.",
            );
            ui.add_space(10.);
            let now = now_ms();
            dialogs::sheet_body(ui, |ui| {
                let mut buttons = Vec::new();
                for (index, n) in s.notifications.iter().enumerate() {
                    if index > 0 {
                        ui.add_space(8.);
                    }
                    // A new message comes above the one that is being read.
                    buttons.push(focus::keep(ui, n.id, |ui| card(ui, n, index, now)));
                }
                // The next message comes under a second click, unread.
                if let Some(at) = buttons.iter().position(pressed) {
                    self.act(Action::DismissNotifications(vec![s.notifications[at].id]));
                    let beside = buttons.get(at + 1).or(buttons[..at].last());
                    if let Some(next) = beside.filter(|_| buttons[at].has_focus()) {
                        next.request_focus();
                    }
                }
            });
            ui.add_space(12.);
            dialogs::right_row(ui, |ui| {
                if s.notifications.len() > 1 && ui.button("Dismiss all").clicked() {
                    self.act(Action::DismissNotifications(
                        s.notifications.iter().map(|n| n.id).collect(),
                    ));
                }
                widgets::primary(ui, "Close").clicked()
            })
            .inner
        });
        if r.dismissed || r.inner {
            self.view.sheet = Sheet::None;
        }
    }

    pub(super) fn notification_settings(
        &self,
        ui: &mut Ui,
        prefs: &mut Preferences,
        muted: bool,
        saved: Sounds,
    ) {
        super::settings::section(ui, "Notifications");
        let means = match prefs.enabled {
            true => {
                "Programs on paired computers can send messages here through the Control API. Open them beside Activity."
            }
            false => "New messages are turned away. Earlier messages stay in Notifications.",
        };
        let send = "Let paired computers send notifications";
        tick_mark::explained(ui, &mut prefs.enabled, send, means);
        if !prefs.enabled {
            return;
        }
        ui.add_space(6.);
        arrows::group(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                widgets::muted(ui, "Notification sound");
                for (style, label) in [
                    (Sound::Chimes, "Chimes"),
                    (Sound::Spoken, "Spoken labels"),
                    (Sound::Silent, "Silent"),
                ] {
                    if marks::choice(ui, prefs.sound == style, label).clicked() {
                        prefs.sound = style;
                    }
                }
            })
        });
        if prefs.sound == Sound::Silent {
            return;
        }
        if prefs.sound == Sound::Spoken {
            widgets::small_muted(
                ui,
                "Only the type is spoken. The subject and message stay on screen.",
            );
        }
        if muted {
            widgets::small_muted(ui, "Mute all sounds is on.");
        } else if saved == Sounds::Muted {
            widgets::small_muted(
                ui,
                "Save settings to turn sounds back on before previewing.",
            );
        } else {
            ui.add_space(3.);
            ui.horizontal_wrapped(|ui| {
                widgets::muted(ui, "Preview");
                for kind in Kind::ALL {
                    let r = ui.button(kind.label());
                    if said::named(r, &format!("{} sound preview", kind.label())).clicked() {
                        self.act(Action::PreviewNotification(prefs.sound, kind));
                    }
                }
            });
        }
    }
}

/// Returns its Dismiss button.
fn card(ui: &mut Ui, n: &Received, index: usize, now: i64) -> Response {
    let pal = Palette::of(ui.ctx());
    let accent = match n.note.kind {
        Kind::Info => pal.route,
        Kind::Success => pal.added,
        Kind::Urgent => pal.changed,
    };
    Frame::new()
        .inner_margin(Margin::symmetric(15, 12))
        .corner_radius(theme::form(ui.ctx()).radius)
        .fill(pal.ground)
        .stroke((1., pal.border()))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let (_, dismiss) = rows::Ends::new(ui, ("notification", n.id))
                .wrap()
                .least(175.)
                .show(
                    ui,
                    |ui| {
                        ui.label(
                            RichText::new(n.note.kind.label())
                                .color(accent)
                                .family(theme::semibold()),
                        );
                        widgets::muted(ui, format!("from {}", n.name));
                    },
                    |ui| {
                        widgets::small_muted(ui, widgets::ago(now, n.at_ms));
                        links::room(ui);
                        let r = widgets::quiet(ui, "Dismiss", None);
                        said::named(
                            r,
                            &format!("Dismiss notification {} from {}", index + 1, n.name),
                        )
                    },
                );
            ui.add_space(7.);
            let title = RichText::new(&n.note.subject)
                .family(theme::semibold())
                .size(17.);
            let r = ui.add(Label::new(title).wrap());
            said::heading(ui, &r, &n.note.subject, 2);
            ui.add_space(2.);
            ui.add(Label::new(&n.note.message).wrap());
            dismiss
        })
        .inner
}
