//! The sheet that adds a project: its folder on this computer, and a name.

use super::command_fields::named;
use super::widgets::{self, display_path};
use super::{App, Sheet, dialogs, said};
use crate::core::Action;
use crate::model::Project;
use crate::proposals::long_label;
use crate::transfer::home;
use egui::Ui;
use std::path::{Path, PathBuf};

impl App {
    pub(super) fn start_new_project(&mut self) {
        if let Some(folder) = self.pick_folder("Choose the project's folder") {
            let name = folder_name(&folder);
            self.view.sheet = Sheet::NewProject { name, folder };
        }
    }

    pub(super) fn new_project_sheet(
        &mut self,
        ui: &mut Ui,
        s: &crate::core::UiState,
        mut name: String,
        mut folder: PathBuf,
    ) {
        let r = dialogs::sheet(ui, "new_project", 460.0, true, |ui| {
            dialogs::sheet_title(ui, "New project");
            widgets::muted(ui, "Folder on this computer");
            ui.label(widgets::mono(display_path(&folder)));
            if widgets::quiet(ui, "Choose another folder", None).clicked()
                && let Some(f) = self.pick_folder("Choose the project's folder")
            {
                if name == folder_name(&folder) {
                    name = folder_name(&f);
                }
                folder = f;
            }
            also_used(ui, &s.projects, &folder);
            widgets::next_label(ui, "Name");
            let edit = widgets::field(
                ui,
                egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY),
            );
            named(&edit, "Name of the project", &name);
            if edit.gained_focus() || !edit.has_focus() && ui.memory(|m| m.focused().is_none()) {
                edit.request_focus();
            }
            let enter = widgets::entered(ui, &edit);
            widgets::small_muted(
                ui,
                "Other computers get this name too. You can add more folders later.",
            );
            let problem = name_problem(&name, &folder);
            if let Some(why) = &problem {
                let error = widgets::error_text(ui, why);
                // The folder's name is no fault of this field.
                if long_label(&name).is_some() {
                    said::error_of(ui, &edit, &error);
                }
            }
            let ok = problem.is_none() && !name.trim().is_empty();
            match dialogs::button_row(ui, "Create project", false, ok) {
                Some(answer) => Some(answer),
                None if enter && ok => Some(true),
                None => None,
            }
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = Sheet::None,
            (_, Some(true)) => {
                let existing = s.projects.iter().map(|p| p.id).collect();
                self.view.creating = Some((name.trim().to_owned(), folder.clone(), existing));
                self.view.select_when_added = None;
                self.act(Action::CreateProject {
                    name: name.trim().to_string(),
                    folder,
                });
                self.view.sheet = Sheet::None;
                // Shown once added, which needs the panel back.
                self.view.selection = None;
            }
            _ => self.view.sheet = Sheet::NewProject { name, folder },
        }
    }
}

/// Says which of `projects` has `folder` already, if one does, however it
/// spells it.
pub(super) fn also_used(ui: &mut Ui, projects: &[Project], folder: &Path) {
    let has = |p: &&Project| {
        let mut places = p.folders.iter().filter_map(|f| f.local_path.as_deref());
        places.any(|at| home::is_one(at, folder))
    };
    if let Some(other) = projects.iter().find(has) {
        widgets::small_muted(
            ui,
            format!(
                "Also used by {}. Changes and deletions here affect both projects.",
                other.name
            ),
        );
    }
}

/// Why the project can't be created as entered, for an inline error. Any
/// name will do that isn't too long; a blank one only disables the button.
/// The folder's name is checked too: other computers use it as a folder name.
fn name_problem(name: &str, folder: &Path) -> Option<String> {
    if name.trim().is_empty() {
        return None;
    }
    let folder = || {
        crate::naming::name_problem("Folder", &folder_name(folder))
            .map(|why| format!("{why} Rename the folder on disk or choose another one."))
    };
    long_label(name).or_else(folder)
}

fn folder_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::name_problem;
    use std::path::Path;

    #[test]
    fn a_name_longer_than_other_computers_show_is_a_problem() {
        let folder = Path::new("/work/app");
        assert_eq!(name_problem(&"n".repeat(100), folder), None);
        let long = name_problem(&"n".repeat(101), folder).unwrap();
        assert!(long.contains("over 100 characters"), "{long}");
    }

    #[test]
    fn a_trailing_space_while_typing_a_project_name_is_no_problem() {
        let folder = Path::new("/work/app");
        assert_eq!(name_problem("My ", folder), None);
        assert_eq!(name_problem("What Next?", folder), None);
        // The folder name is used as it is on disk.
        assert!(name_problem("My", Path::new("/work/app ")).is_some());
    }
}
