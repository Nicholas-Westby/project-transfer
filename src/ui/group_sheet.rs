//! The sheet that names a group of the project list, a new one or one there
//! is.

use super::command_fields::named;
use super::selection::name_of;
use super::{App, Sheet, dialogs, groups_sheet, said, widgets};
use crate::core::UiState;
use crate::model::ProjectId;
use crate::model::project_groups::{GroupEdit, MAX_NAME};
use egui::{TextEdit, Ui};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    /// The group that gets another name, or None for a new one.
    of: Option<Uuid>,
    name: String,
    /// What a new one takes in.
    projects: Vec<ProjectId>,
    /// The button was pressed, so that an empty name is said to be one.
    tried: bool,
    /// The sheet of all groups it was opened from, which it goes back to.
    back: Option<groups_sheet::Draft>,
}

impl Draft {
    pub fn back_to(self, all: &groups_sheet::Draft) -> Draft {
        Draft {
            back: Some(all.clone()),
            ..self
        }
    }

    pub fn new(projects: Vec<ProjectId>) -> Draft {
        Draft {
            of: None,
            name: String::new(),
            projects,
            tried: false,
            back: None,
        }
    }

    pub fn renaming(id: Uuid, name: &str) -> Draft {
        Draft {
            of: Some(id),
            name: name.to_owned(),
            ..Draft::new(Vec::new())
        }
    }
}

impl App {
    pub(super) fn group_sheet(&mut self, ui: &mut Ui, s: &UiState, mut draft: Draft) {
        let problem = self.groups(s).problem(&draft.name, draft.of);
        let r = dialogs::sheet(ui, "project_group", dialogs::CONFIRM_WIDTH, true, |ui| {
            let (title, save) = match draft.of {
                Some(_) => ("Rename group", "Rename"),
                None => ("New group", "Create group"),
            };
            dialogs::sheet_title(ui, title);
            widgets::muted(ui, "Name");
            let edit = TextEdit::singleline(&mut draft.name)
                .char_limit(MAX_NAME)
                .desired_width(f32::INFINITY);
            let edit = widgets::field(ui, edit);
            named(&edit, "Name of the group", &draft.name);
            if ui.memory(|m| m.focused().is_none()) {
                edit.request_focus();
            }
            let enter = widgets::entered(ui, &edit);
            let about = match (draft.of, draft.projects.as_slice()) {
                (Some(_), _) => "Its projects stay in it.".into(),
                (None, []) => {
                    "The project list shows one group at a time. Swap with the title of the list."
                        .into()
                }
                (None, [one]) => format!("{} moves there.", name_of(s, *one)),
                (None, many) => format!("{} projects move there.", many.len()),
            };
            widgets::small_muted(ui, about);
            let typed = !draft.name.trim().is_empty();
            if let Some(why) = problem.as_ref().filter(|_| typed || draft.tried) {
                let error = widgets::error_text(ui, why);
                said::error_of(ui, &edit, &error);
            }
            let answer = dialogs::button_row(ui, save, false, true);
            answer.or(enter.then_some(true))
        });
        let after = |back: Option<groups_sheet::Draft>| match back {
            Some(all) => Sheet::ProjectGroups(all),
            None => Sheet::None,
        };
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = after(draft.back),
            (_, Some(true)) if problem.is_none() => {
                let back = draft.back.take().map(|all| all.without(&draft.projects));
                self.save_group(s, draft, back.is_none());
                self.view.sheet = after(back);
            }
            (_, Some(true)) => {
                draft.tried = true;
                self.view.sheet = Sheet::ProjectGroup(draft);
            }
            _ => self.view.sheet = Sheet::ProjectGroup(draft),
        }
    }

    /// `show`: a new group with nothing in it shows in the project list, or
    /// nothing in sight would say that it is there.
    fn save_group(&mut self, s: &UiState, draft: Draft, show: bool) {
        let Draft { name, projects, .. } = draft;
        if let Some(id) = draft.of {
            return self.edit_groups(s, GroupEdit::Rename(id, name));
        }
        let id = Uuid::new_v4();
        let made = GroupEdit::Create {
            id,
            name,
            projects: projects.clone(),
        };
        if projects.is_empty() {
            self.edit_groups(s, made);
            if show {
                self.show_group(s, Some(id));
            }
        } else {
            self.move_out(s, made, &projects, false);
        }
    }
}
