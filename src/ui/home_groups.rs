//! The groups of the projects on Home, side by side, to swap between: a
//! line of the ones in no other, and under it one for what is in the group
//! that shows, or in one around it.

use super::tips::Tips as _;
use super::{App, Sheet, focus, links, marks, rows, widgets};
use crate::core::UiState;
use crate::model::project_groups::{MAIN, ProjectGroups};
use egui::Ui;
use std::fmt::Debug;
use std::hash::Hash;
use uuid::Uuid;

/// The lines in one pass.
struct Tabs<'a> {
    s: &'a UiState,
    groups: &'a ProjectGroups,
    now: Option<Uuid>,
    /// The one that was chosen.
    show: Option<Option<Uuid>>,
}

impl Tabs<'_> {
    /// One to choose, `on` where it shows or holds what does. It goes by
    /// `key` in its line.
    fn tab(
        &mut self,
        ui: &mut Ui,
        key: impl Hash + Debug,
        (id, name): (Option<Uuid>, &str),
        on: bool,
    ) {
        let held = self.s.projects.iter();
        let count = held.filter(|p| self.groups.holds(id, p.id)).count();
        let text = format!("{name} ({count})");
        let pad = 2.0 * ui.spacing().button_padding.x;
        // On the line itself: a part of it can't end it.
        rows::room_for(ui, widgets::text_width(ui, text.as_str()) + pad);
        let r = focus::keep(ui, key, |ui| marks::choice(ui, on, text));
        if r.clicked() && id != self.now {
            self.show = Some(id);
        }
    }

    /// What is in the group `outer`, of which `chosen` shows or holds what
    /// does. Without one that is all of it.
    fn inside(&mut self, ui: &mut Ui, outer: Uuid, name: &str, chosen: Option<Uuid>) {
        let inside = self.groups.inside(Some(outer));
        ui.horizontal_wrapped(|ui| {
            let all = format!("All of {name}");
            self.tab(ui, "all", (Some(outer), &all), chosen.is_none());
            for g in inside {
                let on = chosen == Some(g.id);
                self.tab(ui, g.id, (Some(g.id), &g.name), on);
            }
        });
    }
}

impl App {
    /// The groups side by side, and the way to manage them.
    pub(super) fn group_tabs(&mut self, ui: &mut Ui, s: &UiState) {
        let groups = self.groups(s).clone();
        let now = groups.showing().map(|g| g.id);
        let way = groups.way(now);
        let mut tabs = Tabs {
            s,
            groups: &groups,
            now,
            show: None,
        };
        ui.horizontal_wrapped(|ui| {
            let outermost = groups.inside(None).into_iter();
            let named = outermost.map(|g| (Some(g.id), g.name.as_str()));
            for (id, name) in std::iter::once((None, MAIN)).chain(named) {
                let on = id == way.first().copied();
                tabs.tab(ui, ("home group", id), (id, name), on);
            }
            // The last two stay themselves however many groups come first.
            let mut link = |words| {
                links::room(ui);
                rows::room_for(ui, widgets::text_width(ui, words));
                focus::keep(ui, words, |ui| widgets::quiet(ui, words, None))
            };
            let new = link("New group…")
                .tip("Keep some projects out of sight until you show their group.");
            if new.clicked() {
                self.view.sheet = Sheet::ProjectGroup(super::group_sheet::Draft::new(vec![]));
            }
            if link("Manage groups…").clicked() {
                let draft = super::groups_sheet::Draft::new(&groups);
                self.view.sheet = Sheet::ProjectGroups(draft);
            }
        });
        for (n, outer) in way.iter().enumerate() {
            let Some(g) = groups.get(*outer).filter(|_| groups.leads_on(*outer)) else {
                break;
            };
            let chosen = way.get(n + 1).copied();
            focus::keep(ui, ("inside", *outer), |ui| {
                tabs.inside(ui, *outer, &g.name, chosen);
            });
        }
        if let Some(to) = tabs.show {
            self.show_group(s, to);
        }
    }
}
