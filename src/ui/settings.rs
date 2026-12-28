//! Settings: this computer's name, the Projects folder, the theme, updates,
//! checks for changes, the ignore list, the types of input, the log folder
//! and the control API. They are on three tabs, with one search over all of
//! them (`search`).

use super::command_search::Search;
use super::tour::{self, Target};
use super::{App, Sheet, control_api, dialogs, focus, settings_name, sheets, widgets};
use crate::core::{UiState, UpdateState};
use egui::{Rect, Response, Ui};

mod draft;
mod search;
mod tabs;
pub use draft::Draft;
pub(super) use search::{Item, titles};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Section {
    #[default]
    General,
    Ignores,
    Advanced,
}

impl Section {
    const ALL: [Section; 3] = [Section::General, Section::Ignores, Section::Advanced];

    fn label(self) -> &'static str {
        match self {
            Section::General => "General",
            Section::Ignores => "Ignore list",
            Section::Advanced => "Advanced",
        }
    }
}

/// The heading of a part of Settings. A search leaves parts out, so any of
/// them can be the first in view.
pub(super) fn section(ui: &mut Ui, text: &str) -> Response {
    match ui.min_rect().height() > 0.0 {
        true => widgets::next_section(ui, text),
        false => widgets::section(ui, text),
    }
}

/// The title, the tabs and the search. That is beside the tabs or, in a
/// narrow window, beside the title: a line of its own would take most of
/// what a low one has left for the settings.
fn head(ui: &mut Ui, d: &mut Draft) {
    const TITLE: &str = "Settings";
    const SEARCH: &str = "Search settings";
    const APART: f32 = 8.0;
    let between = ui.spacing().item_spacing.x;
    let padding = 2.0 * ui.spacing().button_padding.x;
    let tab = |t: Section| widgets::text_width(ui, t.label()) + padding + between;
    let tabs: f32 = Section::ALL.map(tab).iter().sum();
    let beside = Search::fits(ui, SEARCH, ui.available_width() - tabs - APART);
    // By one name in either place, so that it keeps the keyboard as the
    // window gets narrower.
    let id = ui.scope_id().with(SEARCH);
    let search = |ui: &mut Ui, d: &mut Draft, wide: f32| {
        ui.add_space(APART);
        let nil = uuid::Uuid::nil();
        focus::keep_as(ui, id, |ui| d.search.field_as_wide(ui, nil, SEARCH, wide));
    };
    if beside.is_some() {
        dialogs::sheet_title(ui, TITLE);
    } else {
        let title = ui.horizontal(|ui| {
            let title = widgets::heading(ui, TITLE);
            let room = ui.available_width() - APART - between;
            let wide = Search::fits(ui, SEARCH, room).unwrap_or(0.0);
            search(ui, d, wide);
            title
        });
        dialogs::titled(ui, &title.inner);
    }
    ui.horizontal_wrapped(|ui| {
        choose_tab(ui, d);
        if let Some(wide) = beside {
            search(ui, d, wide);
        }
    });
}

/// None of them is the one that shows while there is something to search
/// for: what that finds is from all three.
fn choose_tab(ui: &mut Ui, d: &mut Draft) {
    let searching = !d.search.query().is_empty();
    let mut all = Rect::NOTHING;
    super::arrows::group(ui, |ui| {
        for tab in Section::ALL {
            let chosen = !searching && d.section == tab;
            let button = super::marks::choice(ui, chosen, tab.label());
            all |= button.rect;
            if chosen {
                sheets::starts_at(ui.ctx(), button.id);
            }
            if button.clicked() {
                button.request_focus();
                d.section = tab;
                *d.search = Search::default();
            }
        }
    });
    tour::mark_at(ui, Target::Tabs, all);
}

impl App {
    pub(super) fn settings_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        if d.recovery.open {
            self.recovery_sheet(ui, s, &mut d.recovery);
            self.view.sheet = Sheet::Settings(d);
            return;
        }
        if d.reveal_control_api {
            d.section = Section::Advanced;
        }
        // A type's editor takes the place of Settings while it is open.
        if d.types.edit(ui) {
            self.view.sheet = Sheet::Settings(d);
            return;
        }
        // A type takes a while to get right, so the ones made or changed
        // here aren't lost to a stray click outside or Escape.
        let types_as_saved = d.types.list == s.me.input_types;
        let r = dialogs::sheet(ui, "settings", 640.0, types_as_saved, |ui| {
            let before = d.search.query();
            head(ui, &mut d);
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            let query = d.search.query();
            let searching = !query.is_empty();
            if query != before {
                // The tabs above say whether one of them is shown.
                ui.ctx().request_repaint();
            }
            let tab = d.section;
            let view = match searching {
                true => search::find(&query, &s.me, s.update != UpdateState::Off),
                false => search::on(tab),
            };
            let from_top = match searching {
                true => query != before,
                false => !d.shown.contains(&tab),
            };
            if from_top && !searching {
                d.shown.push(tab);
            }
            let entered = d.search.enter.results(ui);
            ui.push_id((searching, tab), |ui| {
                dialogs::sheet_tab(ui, from_top, |ui| match searching {
                    true => self.found(ui, s, &mut d, &view),
                    false => self.tab(ui, s, &mut d, tab, &view),
                })
            });
            // Some of what it leads to acts at once, such as a theme.
            d.search.enter.lead(ui, entered.filter(|_| searching), true);
            let fine = holds_up(ui, s, &d, &view);
            let offer = |ui: &mut Ui| {
                // Its steps are on this tab.
                if !searching && tab == Section::General {
                    tour::offer_beside(ui, tour::Topic::Settings);
                }
            };
            let pair = dialogs::button_pair_beside(ui, "Save settings", false, fine, offer);
            tour::mark(ui, Target::Save, &pair[1]);
            dialogs::answer(pair)
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = Sheet::None,
            (_, Some(true)) => {
                d.ignores.add();
                for a in d.actions(&s.me) {
                    self.act(a);
                }
                self.view.sheet = Sheet::None;
            }
            _ => {
                if matches!(self.view.sheet, Sheet::Settings(_)) {
                    self.view.sheet = Sheet::Settings(d);
                }
            }
        }
    }
}

/// Whether every field can be saved. Where one that can't is out of view,
/// this says on which tab it is.
fn holds_up(ui: &mut Ui, s: &UiState, d: &Draft, view: &[Item]) -> bool {
    let timeout = control_api::timeout(&d.remote_minutes).is_some();
    let limit = d.recovery.value().is_some();
    let patterns = d.ignores.can_save();
    let name = !settings_name::holds_up(&d.name, &s.me);
    let hidden = |fine: bool, item: Item| !fine && !view.contains(&item);
    if hidden(timeout, Item::Timeout) || hidden(limit, Item::Recovery) {
        widgets::error_text(ui, "Check the highlighted fields in Advanced.");
    }
    if hidden(patterns, Item::Patterns) {
        widgets::error_text(ui, "Finish or clear the pattern in Ignore list.");
    }
    if hidden(name, Item::Name) {
        widgets::error_text(ui, "Check this computer's name in General.");
    }
    timeout && limit && patterns && name
}
