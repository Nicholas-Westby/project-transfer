//! The list of a project's commands by their groups. Each group is a card
//! under a heading that folds it, and one inside another is a part of that
//! one's card. A folded group says how many commands it holds and whether
//! any runs. While the list is searched, all that is found shows.

use super::fold::{self, Heading};
use super::organize::{self, Item, List};
use super::theme::Palette;
use super::{App, deleted_row, first_result, focus, widgets};
use crate::chain::number;
use crate::core::{Action, RunStatus, UiState};
use crate::model::groups::{CommandOrder, Fold, Row};
use crate::model::{Project, outline};
use egui::{Rangef, Ui};

/// Between the rows of a group and the first one inside it.
const APART: f32 = 8.0;

/// The list as it is drawn in this pass.
pub(super) struct Shown<'a> {
    pub s: &'a UiState,
    pub p: &'a Project,
    pub list: &'a List<'a>,
    /// With every group open while the list is searched.
    pub order: &'a CommandOrder,
    pub searched: bool,
    pub compact: bool,
    /// From the start of the list to where a row in a group ends.
    pub across: Rangef,
    /// The row that takes the keyboard from one that was deleted.
    pub next: Option<Row>,
}

impl App {
    /// Draws the list, and the rows in no group last.
    pub(super) fn command_groups(&mut self, ui: &mut Ui, all: &Shown<'_>) {
        for (n, at) in outline::children(&all.order.groups, None)
            .into_iter()
            .enumerate()
        {
            self.command_group(ui, all, at, &number("", n));
        }
        let loose = &all.order.loose;
        let held = all.list.visible(loose, all.order.alphabetical);
        if held.is_empty() {
            return;
        }
        let folded = all.order.loose_folded && !all.order.groups.is_empty();
        if !all.order.groups.is_empty() {
            focus::keep(ui, "ungrouped", |ui| {
                if heading(ui, all, "Ungrouped", folded, &held) {
                    let fold = Action::FoldCommands(all.p.id, Fold::Ungrouped, !folded);
                    self.act(fold);
                }
            });
        }
        if !folded {
            self.command_rows(ui, all, held);
        }
    }

    /// The group at `at` with all that is in it, unless nothing there is.
    fn command_group(&mut self, ui: &mut Ui, all: &Shown<'_>, at: usize, numbered: &str) {
        let groups = &all.order.groups;
        let g = &groups[at];
        let inside = &groups[at..outline::end(groups, at)];
        let rows: Vec<Row> = inside.iter().flat_map(|g| g.rows.iter().copied()).collect();
        let held = all.list.visible(&rows, false);
        if held.is_empty() {
            return;
        }
        let name = outline::full_name(groups, at);
        organize::card(ui, g.color, g.depth > 0, |ui| {
            focus::keep(ui, ("group", &name), |ui| {
                let title = format!("{numbered} · {}", g.name);
                if heading(ui, all, &title, g.folded, &held) {
                    let group = Fold::Group(name.clone());
                    self.act(Action::FoldCommands(all.p.id, group, !g.folded));
                }
            });
            if g.folded {
                return;
            }
            let own = all.list.visible(&g.rows, all.order.alphabetical);
            let mut above = !own.is_empty();
            self.command_rows(ui, all, own);
            for (n, inner) in outline::children(groups, Some(at)).into_iter().enumerate() {
                let end = ui.min_rect().bottom();
                if std::mem::take(&mut above) {
                    ui.add_space(APART);
                }
                self.command_group(ui, all, inner, &number(numbered, n));
                above |= ui.min_rect().bottom() > end + APART;
            }
        });
    }

    fn command_rows(&mut self, ui: &mut Ui, all: &Shown<'_>, items: Vec<Item<'_>>) {
        // Room between two rows and none under the last, where a group's
        // box has its own.
        let mut apart = false;
        for item in items {
            if apart {
                ui.add_space(6.0);
            }
            let row = |app: &mut App, ui: &mut Ui| match item {
                Item::Here(c) => app.command_row(ui, all.s, all.p, c),
                Item::There(peer, c) => app.remote_row(ui, all.s, peer, c, false),
            };
            let led = (all.next == Some(item.key())).then(|| first_result::before(ui));
            apart = match all.compact {
                true => self.compact_row(ui, all.s, item, (false, all.across), row),
                false => {
                    focus::keep(ui, item.key(), |ui| row(self, ui));
                    true
                }
            };
            self.view.command_search.enter.lead(ui, led, !all.compact);
        }
    }

    /// The row that gets the keyboard in this pass, as the one it was on
    /// was deleted.
    pub(super) fn after_deleted(
        &mut self,
        ui: &Ui,
        list: &List<'_>,
        order: &CommandOrder,
    ) -> Option<Row> {
        self.view.deleted.as_ref()?;
        let rows = order.unfolded();
        let shown = rows.into_iter();
        let shown = shown.flat_map(|rows| list.visible(rows, order.alphabetical));
        let shown: Vec<_> = shown.map(|item| item.key()).collect();
        deleted_row::next(&mut self.view.deleted, ui, &shown)
    }
}

/// The heading of a group that holds `held`, in the groups in it too.
/// Returns whether it was pressed to fold the group or to open it. A list
/// that is searched folds nothing, and its headings are no buttons.
fn heading(ui: &mut Ui, all: &Shown<'_>, title: &str, folded: bool, held: &[Item<'_>]) -> bool {
    if all.searched {
        ui.horizontal(|ui| {
            ui.set_min_height(fold::TALL);
            ui.add_space(fold::before_title(ui));
            widgets::section(ui, title);
        });
        return false;
    }
    let pal = Palette::of(ui.ctx());
    let count = widgets::plural(held.len() as u64, "command", "commands");
    let runs = held.iter().filter_map(|item| item.run(all.s));
    let runs = runs.filter(|r| r.status == RunStatus::Running).count();
    let going = (runs > 0).then(|| (format!("{runs} running"), pal.route));
    let heading = Heading {
        title,
        size: 15.0,
        color: pal.ink,
        holds: [(count, pal.muted())].into_iter().chain(going).collect(),
        folded,
        place: None,
    };
    fold::heading(ui, &heading).1
}
