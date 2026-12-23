//! Help: what the app does that its window doesn't show by itself, one
//! topic at a time. A new topic is a `Topic`, its title, and its body in
//! `help_sheet`; the list of topics shows once there is more than one.

use super::{
    App, Sheet, command_search::Search, control_api, dialogs, help_keys, help_search, settings,
};
use crate::core::UiState;
use egui::Ui;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Topic {
    /// How other programs on this computer run remote commands.
    #[default]
    ControlApi,
    /// Using the window by keyboard, and its text size.
    Keys,
    Guide,
}

impl Topic {
    /// Every topic, in the order Help lists them.
    pub const ALL: &'static [Topic] = &[Topic::ControlApi, Topic::Keys, Topic::Guide];

    pub fn title(self) -> &'static str {
        match self {
            Topic::Guide => "Project guide",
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
    search: Search,
}

/// What a topic's body asked for.
pub(super) enum Asked {
    OpenSettings,
    Recovery,
}

impl App {
    pub(super) fn help_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        let r = dialogs::sheet(ui, "help", 680.0, true, |ui| {
            dialogs::sheet_title(ui, "Help");
            let before = (d.topic, d.search.query());
            let compact = ui.available_width() < 540.;
            if Topic::ALL.len() > 1 {
                super::arrows::group(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for t in Topic::ALL {
                            let chosen = d.topic == *t && before.1.is_empty();
                            let label = if compact && *t == Topic::Keys {
                                "Keyboard"
                            } else {
                                t.title()
                            };
                            let button = super::marks::choice(ui, chosen, label);
                            if super::said::named(button, t.title()).clicked() {
                                d = Draft {
                                    topic: *t,
                                    ..Default::default()
                                };
                            }
                        }
                    })
                });
                ui.add_space(6.0);
            }
            ui.horizontal_wrapped(|ui| d.search.field(ui, uuid::Uuid::nil(), "Search help"));
            ui.add_space(8.);
            let query = d.search.query();
            let found = d.search.enter.results(ui);
            let asked = dialogs::sheet_text(ui, "Help text", |ui| {
                if before.0 != d.topic || before.1 != query {
                    ui.scroll_to_cursor(Some(egui::Align::Min));
                }
                match d.topic {
                    _ if !query.is_empty() => help_search::results(ui, s, &query),
                    Topic::Guide => help_search::guide(ui, ""),
                    Topic::ControlApi => control_api::help(ui, s, &mut d.copied),
                    Topic::Keys => {
                        help_keys::help(ui);
                        None
                    }
                }
            });
            d.search.enter.lead(ui, found, false);
            ui.add_space(12.0);
            let close = dialogs::right_row(ui, |ui| ui.button("Close").clicked()).inner;
            (asked, close)
        });
        let (asked, close) = r.inner;
        self.view.sheet = match asked {
            Some(Asked::Recovery) => {
                self.act(crate::core::Action::ShowRecovery);
                let mut draft = settings::Draft::from(&s.me);
                draft.section = settings::Section::Advanced;
                draft.recovery.open = true;
                Sheet::Settings(draft)
            }
            Some(Asked::OpenSettings) => Sheet::Settings(settings::Draft {
                reveal_control_api: true,
                ..settings::Draft::from(&s.me)
            }),
            None if close || r.dismissed => Sheet::None,
            None => Sheet::Help(d),
        };
    }
}
