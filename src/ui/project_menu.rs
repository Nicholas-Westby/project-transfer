//! The menu of a project's row in the list: its folders, each shown in the
//! system's file manager, and the groups it can go to. On one of several
//! ticked rows it moves all of them.

use super::{App, menu, tips, widgets};
use crate::core::{Action, UiState};
use crate::model::{Folder, Os, ProjectId};
use egui::{Button, Response, Ui};

impl App {
    /// The menu of `row`, that of the project `id`.
    pub(super) fn project_menu(&mut self, s: &UiState, id: ProjectId, row: &Response) {
        let Some(p) = s.project(id) else {
            return;
        };
        let some: Vec<ProjectId> = match &self.view.selection {
            // Those on the other computer alone are in no group here, and
            // those of other groups are out of sight.
            Some(sel) if sel.ticked.contains(&id) => {
                let shown = self.shown(s).into_iter().map(|p| p.id);
                shown.filter(|id| sel.ticked.contains(id)).collect()
            }
            _ => vec![id],
        };
        let (mut reveal, mut to) = (None, None);
        menu::of_row(row, &format!("Menu for {}", p.name)).show(|ui| {
            if let [_] = some[..] {
                for f in &p.folders {
                    if folder_item(ui, f) {
                        reveal = Some(f.id);
                    }
                }
                ui.separator();
            } else {
                menu::note(ui, &format!("{} ticked projects", some.len()));
            }
            to = self.move_items(ui, s, &some);
        });
        if let Some(f) = reveal {
            self.act(Action::RevealFolder(id, f));
        }
        if let Some(to) = to {
            let by_key = !row.ctx.input(|i| i.pointer.any_click());
            self.send_to(s, some, to, by_key);
        }
    }
}

/// Shows the folder `f` in the file manager. True once chosen.
fn folder_item(ui: &mut Ui, f: &Folder) -> bool {
    let here = f.local_path.as_ref();
    let r = ui.add_enabled(here.is_some(), Button::new(reveal_words(Some(&f.name))));
    let Some(path) = here else {
        let why = "This folder has no place on this computer yet. Choose one in the project.";
        tips::off(r, why);
        return false;
    };
    tips::item(r, widgets::display_path(path)).clicked()
}

/// What the item says that shows a folder, by its name where the menu isn't
/// of that folder alone.
pub(super) fn reveal_words(name: Option<&str>) -> String {
    let name = name.map(|n| format!(" {n}")).unwrap_or_default();
    match Os::current() {
        Os::MacOs => format!("Reveal{name} in Finder"),
        Os::Windows => format!("Reveal{name} in File Explorer"),
        Os::Linux => format!("Open{name} in file manager"),
    }
}
