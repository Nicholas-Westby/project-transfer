//! Help: what the app does that its window doesn't show by itself, one
//! topic at a time. A new topic is a `Topic`, its title, and its body in
//! `help_sheet`; the list of topics shows once there is more than one.

use super::{App, Sheet, control_api, dialogs, help_keys, settings};
use crate::core::UiState;
use egui::Ui;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Topic {
    /// How other programs on this computer run remote commands.
    #[default]
    ControlApi,
    /// Using the window by keyboard, and its text size.
    Keys,
}

impl Topic {
    /// Every topic, in the order Help lists them.
    pub const ALL: &'static [Topic] = &[Topic::ControlApi, Topic::Keys];

    pub fn title(self) -> &'static str {
        match self {
            Topic::ControlApi => "Control API",
            Topic::Keys => "Keyboard, screen readers and text size",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub topic: Topic,
    /// The topic's text was copied since the sheet opened.
    pub copied: bool,
}

/// What a topic's body asked for.
pub(super) enum Asked {
    OpenSettings,
}

impl App {
    pub(super) fn help_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        let r = dialogs::sheet(ui, "help", 680.0, true, |ui| {
            dialogs::sheet_title(ui, "Help");
            if Topic::ALL.len() > 1 {
                super::arrows::row(ui, |ui| {
                    for t in Topic::ALL {
                        if super::marks::choice(ui, d.topic == *t, t.title()).clicked() {
                            d = Draft {
                                topic: *t,
                                copied: false,
                            };
                        }
                    }
                });
                ui.add_space(10.0);
            }
            let asked = dialogs::sheet_text(ui, "Help text", |ui| match d.topic {
                Topic::ControlApi => control_api::help(ui, s, &mut d.copied),
                Topic::Keys => {
                    help_keys::help(ui);
                    None
                }
            });
            ui.add_space(12.0);
            let close = dialogs::right_row(ui, |ui| ui.button("Close").clicked()).inner;
            (asked, close)
        });
        let (asked, close) = r.inner;
        self.view.sheet = match asked {
            Some(Asked::OpenSettings) => Sheet::Settings(settings::Draft {
                reveal_control_api: true,
                ..settings::Draft::from(&s.me)
            }),
            None if close || r.dismissed => Sheet::None,
            None => Sheet::Help(d),
        };
    }
}
