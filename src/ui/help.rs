//! Help: what the app does that its window doesn't show by itself, one
//! topic at a time. A new topic is a `Topic`, its title, and its body in
//! `help_sheet`; the list of topics shows once there is more than one.

use super::{
    App, Sheet, add_command, command_search::Search, control_api, dialogs, help_keys, help_search,
    scratchpad, settings, tour,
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
    /// The narrated tours, to start from here.
    Tours,
}

impl Topic {
    /// Every topic, in the order Help lists them.
    pub const ALL: &'static [Topic] = &[Topic::ControlApi, Topic::Keys, Topic::Guide, Topic::Tours];

    pub fn title(self) -> &'static str {
        match self {
            Topic::Guide => "Project guide",
            Topic::ControlApi => "Control API",
            Topic::Keys => "Keyboard, screen readers and text size",
            Topic::Tours => "Tours",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub topic: Topic,
    /// The control API's topic: which of its texts shows.
    pub api: control_api::Instructions,
    search: Search,
}

impl Draft {
    /// Help as if `text` was typed in its search.
    pub(super) fn searching(text: &str) -> Draft {
        let mut d = Draft::default();
        d.search.show(uuid::Uuid::nil(), text.into());
        d
    }
}

/// What a topic's body asked for.
pub(super) enum Asked {
    OpenSettings,
    Recovery,
    Tour(tour::Topic),
    Highlights,
}

impl App {
    pub(super) fn help_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        let a_project = self.view.selected.is_some() || !self.shown(s).is_empty();
        let r = dialogs::sheet(ui, "help", 680.0, true, |ui| {
            dialogs::sheet_title(ui, "Help");
            let before = (d.topic, d.search.query());
            let compact = ui.available_width() < 540.;
            if Topic::ALL.len() > 1 {
                super::arrows::group(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let hidden = |t: &Topic| s.me.hide_tours && *t == Topic::Tours;
                        for t in Topic::ALL.iter().filter(|t| !hidden(t)) {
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
                    Topic::Guide => help_search::guide(ui, s, ""),
                    Topic::ControlApi => control_api::help(ui, s, &mut d.api),
                    Topic::Keys => {
                        help_keys::help(ui);
                        None
                    }
                    Topic::Tours => match tour::list(ui, a_project, !s.projects.is_empty())? {
                        tour::Listed::Film => Some(Asked::Highlights),
                        tour::Listed::Tour(topic) => Some(Asked::Tour(topic)),
                    },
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
            Some(Asked::Highlights) => {
                self.offer_highlights();
                Sheet::None
            }
            Some(Asked::Tour(topic)) => {
                self.tour.open(topic);
                self.toured(s, topic)
            }
            None if close || r.dismissed => Sheet::None,
            None => Sheet::Help(d),
        };
    }

    /// The sheet a tour is of, or none for one of the window, with the
    /// project in it.
    fn toured(&mut self, s: &UiState, topic: tour::Topic) -> Sheet {
        if topic.of_a_project() {
            // One of the group that shows: a tour changes no setting, and
            // the list would swap to the group of any other.
            let first = || self.shown(s).first().map(|p| p.id);
            let id = self.view.selected.or_else(first);
            self.show_project(id);
        }
        match topic {
            tour::Topic::Computers => Sheet::Computers,
            tour::Topic::Settings => Sheet::Settings(settings::Draft::from(&s.me)),
            tour::Topic::Scratchpad => Sheet::Scratchpad(scratchpad::Draft::opened(s)),
            tour::Topic::Editor => match self.view.selected {
                Some(p) => Sheet::AddCommand(add_command::Draft::new(p)),
                None => Sheet::None,
            },
            _ => {
                self.view.selection = None;
                Sheet::None
            }
        }
    }
}
