//! The title of the project list: a menu that swaps between the groups,
//! makes, renames and deletes them, and starts moving several projects.

use super::theme::{Palette, semibold};
use super::tips::Tips as _;
use super::{App, Confirm, Sheet, marks, menu, said, widgets};
use crate::core::UiState;
use crate::model::project_groups::MAIN;
use egui::{FontId, RichText, Ui};
use uuid::Uuid;

/// What the mark beside the title takes, with the gap before it.
const MARK: f32 = 16.0;

impl App {
    /// The list's title, a menu of the groups. Up to `room` points wide.
    pub(super) fn groups_button(&mut self, ui: &mut Ui, s: &UiState, room: f32) {
        let pal = Palette::of(ui.ctx());
        let groups = self.groups(s).clone();
        let showing = groups.showing();
        let title = match showing {
            Some(g) => g.name.as_str(),
            None if groups.is_empty() => "Projects",
            None => MAIN,
        };
        // Beside all that the heading can hold, a small list has room for the
        // title in smaller letters only.
        let wide = |size: f32| {
            let font = FontId::new(size, semibold());
            let text = ui.painter().layout_no_wrap(title.into(), font, pal.ink);
            text.size().x + MARK
        };
        let sizes = [15.0, 14.0, 13.0, 12.0];
        let size = sizes.into_iter().find(|size| wide(*size) <= room);
        let font = FontId::new(size.unwrap_or(15.0), semibold());
        let text = RichText::new(title).font(font).color(pal.ink);
        let button = ui.scope(|ui| {
            ui.set_max_width(room);
            widgets::dropdown(ui, text, false)
        });
        let button = button
            .inner
            .tip("Show another group of projects, or make one.");
        let button = match groups.is_empty() {
            true => button,
            false => said::named(button, &format!("{title}, project group")),
        };
        let count = |id: Option<Uuid>| {
            let all = s.projects.iter();
            all.filter(|p| groups.of(p.id) == id).count()
        };
        let now = showing.map(|g| g.id);
        let at = groups.groups.iter().position(|g| Some(g.id) == now);
        let menu = menu::under(&button, "Project groups").width(220.0);
        let mut show = None;
        let tall = menu::room(ui, &button).y;
        let several = self.shown(s).len() > 1;
        menu.start(at.map_or(0, |i| i + 1)).show(|ui| {
            menu::list(ui, tall, |ui| {
                let main = std::iter::once((None, MAIN));
                let named = groups.groups.iter().map(|g| (Some(g.id), g.name.as_str()));
                for (id, name) in main.chain(named) {
                    let text = format!("{name} ({})", count(id));
                    if marks::choice(ui, id == now, text).clicked() {
                        show = Some(id);
                    }
                }
                ui.separator();
                if ui.button("New group…").clicked() {
                    self.view.sheet = Sheet::ProjectGroup(super::group_sheet::Draft::new(vec![]));
                }
                // What Select in the heading does, for whoever looks for it here.
                if several && ui.button("Move several projects…").clicked() {
                    self.view.selection.get_or_insert_default();
                }
                if let Some(g) = showing
                    && ui.button("Rename group…").clicked()
                {
                    let draft = super::group_sheet::Draft::renaming(g.id, &g.name);
                    self.view.sheet = Sheet::ProjectGroup(draft);
                }
                // Each of them, also one that doesn't show. Main always stays.
                for g in &groups.groups {
                    let delete =
                        RichText::new(format!("Delete group {}…", g.name)).color(pal.removed);
                    if ui.button(delete).clicked() {
                        self.view.confirm = Some(Confirm::DeleteGroup(g.id));
                    }
                }
                ui.separator();
                menu::note(ui, "Right-click a project to move it to another group.");
            });
        });
        if let Some(to) = show {
            self.show_group(s, to);
        }
    }
}
