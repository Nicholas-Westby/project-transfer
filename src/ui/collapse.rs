//! Collapse all, over a list of commands in either view: it puts away what
//! the commands of the list show, and next the groups they are in. Runs
//! go on, and a command that runs later shows as it did before.

use super::organize::Item;
use super::output_reveal::Panel;
use super::tips::Tips as _;
use super::{View, compact, links, rows, said, widgets};
use crate::core::{CommandRun, UiState};
use crate::model::groups::CommandOrder;
use egui::Ui;

/// The rows of a list, also the ones that a search leaves out.
pub(super) struct Rows<'a> {
    all: Vec<Row<'a>>,
    /// Whether every group is folded, where there are groups that fold.
    folded: Option<bool>,
}

struct Row<'a> {
    panel: Panel,
    run: Option<&'a CommandRun>,
    /// It is in no folded group.
    shows: bool,
}

/// What a press does.
#[derive(Clone, Copy, PartialEq)]
enum Does {
    Collapse,
    Expand,
    /// The same for the groups.
    Fold,
    Open,
}

impl Does {
    fn verb(self) -> &'static str {
        match self {
            Does::Collapse => "Collapse all",
            Does::Expand => "Expand all",
            Does::Fold => "Collapse groups",
            Does::Open => "Expand groups",
        }
    }
}

impl<'a> Rows<'a> {
    pub fn new(
        s: &'a UiState,
        items: impl Iterator<Item = Item<'a>>,
        in_list: bool,
        groups: Option<&CommandOrder>,
    ) -> Rows<'a> {
        let shown = groups.map(CommandOrder::unfolded);
        let shows = |item: &Item<'a>| {
            let key = item.key();
            shown
                .iter()
                .all(|rows| rows.iter().any(|r| r.contains(&key)))
        };
        let row = |item: Item<'a>| Row {
            panel: compact::panel(item, in_list),
            run: item.run(s),
            shows: shows(&item),
        };
        let all = items.map(row).collect();
        let groups = groups.filter(|order| !order.groups.is_empty());
        let folded = groups.map(|order| order.unfolded().is_empty());
        Rows { all, folded }
    }

    /// Draws the link, where there is something to put away or to show, and
    /// keeps its room where there is not: a line with no room for it goes on
    /// under itself, and the first run would push the list down. Returns
    /// whether the groups are to fold or open, once it asks that.
    pub fn draw(self, ui: &mut Ui, view: &mut View, names_only: bool) -> Option<bool> {
        let shown = |row: &Row<'_>| match names_only {
            true => view.opened.contains(&row.panel),
            false => row
                .run
                .is_some_and(|run| view.outputs.shows(row.panel, run)),
        };
        let open = self.all.iter().any(|row| row.shows && shown(row));
        let does = match (open, self.folded) {
            (true, _) => Some(Does::Collapse),
            (false, Some(false)) => Some(Does::Fold),
            (false, Some(true)) => Some(Does::Open),
            // The compact view has nothing more to show.
            (false, None) if names_only => None,
            (false, None) if self.all.iter().all(|row| row.run.is_none()) => None,
            (false, None) => Some(Does::Expand),
        };
        let can = match self.folded {
            Some(_) => &[Does::Collapse, Does::Fold, Does::Open][..],
            None => &[Does::Collapse, Does::Expand],
        };
        let wide = can.iter().map(|d| widgets::text_width(ui, d.verb()));
        let wide = wide.fold(0.0, f32::max);
        links::room(ui);
        rows::room_for(ui, wide);
        let pressed = ui.scope(|ui| {
            ui.set_min_width(wide);
            does.filter(|does| pressed(ui, *does, names_only))
        });
        match pressed.inner? {
            Does::Fold => return Some(true),
            Does::Open => return Some(false),
            Does::Collapse if names_only => {
                for row in &self.all {
                    view.opened.remove(&row.panel);
                }
            }
            does @ (Does::Collapse | Does::Expand) => {
                for row in self.all.iter().filter(|row| row.run.is_some()) {
                    view.outputs.show(row.panel, does == Does::Expand);
                }
            }
        }
        None
    }
}

fn pressed(ui: &mut Ui, does: Does, names_only: bool) -> bool {
    let (of, tip) = match does {
        Does::Collapse if names_only => (
            "commands",
            "Fold every command in this list. Running commands continue.",
        ),
        Does::Collapse => (
            "command output",
            "Hide all output in this list, including filtered commands. Running commands continue.",
        ),
        Does::Expand => (
            "command output",
            "Show all output in this list, including filtered commands.",
        ),
        Does::Fold => (
            "",
            "Show only the names of the groups. Running commands continue.",
        ),
        Does::Open => ("", "Show the commands of every group."),
    };
    let verb = does.verb();
    let r = widgets::quiet(ui, verb, None).tip(tip);
    let r = said::named(r, format!("{verb} {of}").trim());
    let open = matches!(does, Does::Collapse | Does::Fold);
    said::expanded(&r, open);
    said::expansion(ui.ctx(), r.id).map_or_else(|| r.clicked(), |want| want != open)
}
