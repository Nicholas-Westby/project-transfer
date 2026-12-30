//! The sheet that names a group of the project list, a new one or one there
//! is.

use super::command_fields::named;
use super::selection::name_of;
use super::{App, Sheet, dialogs, groups_sheet, marks, menu, said, widgets};
use crate::core::UiState;
use crate::model::ProjectId;
use crate::model::project_groups::{GroupEdit, MAX_NAME, ProjectGroups};
use egui::{RichText, TextEdit, Ui};
use uuid::Uuid;

/// Where a group is that is in no other.
pub(super) const NO_GROUP: &str = "Top level";

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    /// The group that gets another name, or None for a new one.
    of: Option<Uuid>,
    name: String,
    /// The group that a new one goes into.
    into: Option<Uuid>,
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
            into: None,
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

/// Which group the new one goes into.
fn place(ui: &mut Ui, groups: &ProjectGroups, into: &mut Option<Uuid>) {
    let name = |id: Option<Uuid>| match id {
        Some(_) => groups.full_name(id),
        None => NO_GROUP.into(),
    };
    let now = name(*into);
    let r = widgets::dropdown(ui, RichText::new(&now), true);
    let r = said::named(r, &format!("{now}, what the new group is inside"));
    let takes = groups.groups.iter().filter(|g| groups.takes_groups(g.id));
    let all: Vec<_> = std::iter::once(None)
        .chain(takes.map(|g| Some(g.id)))
        .collect();
    let start = all.iter().position(|id| id == into);
    let tall = menu::room(ui, &r).y;
    let menu = menu::under(&r, "Inside").start(start.unwrap_or_default());
    menu.show(|ui| {
        menu::list(ui, tall, |ui| {
            for id in all {
                if marks::choice(ui, id == *into, name(id)).clicked() {
                    *into = id;
                }
            }
        });
    });
}

impl App {
    pub(super) fn group_sheet(&mut self, ui: &mut Ui, s: &UiState, mut draft: Draft) {
        let groups = self.groups(s).clone();
        draft.into.take_if(|id| !groups.takes_groups(*id));
        let problem = groups.problem(&draft.name, draft.of, draft.into);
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
            if draft.of.is_none() && !groups.is_empty() {
                widgets::next_label(ui, "Inside");
                place(ui, &groups, &mut draft.into);
            }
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
        let Draft {
            name,
            projects,
            into,
            ..
        } = draft;
        if let Some(id) = draft.of {
            return self.edit_groups(s, GroupEdit::Rename(id, name));
        }
        let id = Uuid::new_v4();
        let made = GroupEdit::Create {
            id,
            name,
            into,
            projects: projects.clone(),
        };
        if projects.is_empty() {
            self.edit_groups(s, made);
            if show {
                self.show_new(s, id);
            }
        } else {
            self.move_out(s, made, &projects, false);
        }
    }
}
