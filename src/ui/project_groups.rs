//! The groups of the project list, such as an archive: swapping
//! between them, and what moves projects from one to another.
//! The window makes each change on its own copy too and shows that until
//! the settings have it, as it does for the list's order.

use super::project_order::SAVE_WAIT;
use super::{App, Sheet, selection, tips};
use crate::core::{Action, UiState};
use crate::model::project_groups::{ARCHIVE, GroupEdit, MAIN, ProjectGroups};
use crate::model::{Project, ProjectId};
use egui::Ui;
use std::time::Instant;
use uuid::Uuid;

/// Groups as just changed, until the settings have them.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    groups: ProjectGroups,
    at: Instant,
}

/// Where the user has projects go.
pub(super) enum To {
    Group(Option<Uuid>),
    /// The archive, which this makes.
    Archive,
    /// A group still to be named.
    New,
}

impl App {
    pub(super) fn groups<'a>(&'a self, s: &'a UiState) -> &'a ProjectGroups {
        match &self.view.groups_asked {
            Some(a) => &a.groups,
            None => &s.me.project_groups,
        }
    }

    /// The projects in the group the list shows, in its order.
    pub(super) fn shown<'a>(&self, s: &'a UiState) -> Vec<&'a Project> {
        let groups = self.groups(s);
        let mut list = self.all_in_order(s);
        list.retain(|p| groups.lists(p.id));
        list
    }

    /// Every project the list shows, those only on the other computer
    /// included: they are in no group, so they are under Main.
    pub(super) fn listed(&self, s: &UiState, shown: &[&Project]) -> Vec<ProjectId> {
        match self.groups(s).showing() {
            None => selection::listed(s, shown),
            Some(_) => shown.iter().map(|p| p.id).collect(),
        }
    }

    pub(super) fn edit_groups(&mut self, s: &UiState, edit: GroupEdit) {
        let mut groups = self.groups(s).clone();
        // What can't be done here is done nowhere, and the sheet that asks
        // for a name says so before.
        if groups.apply(edit.clone()).is_err() {
            return;
        }
        self.act(Action::GroupProjects(edit));
        self.hold_groups(groups);
    }

    fn hold_groups(&mut self, groups: ProjectGroups) {
        let at = Instant::now();
        self.view.groups_asked = Some(Asked { groups, at });
    }

    /// A project of this window's transfer took the other computer's id.
    /// The settings follow a moment later, and until then its group holds
    /// it here.
    pub(super) fn follow_groups(&mut self, s: &UiState, from: ProjectId, to: ProjectId) {
        let mut groups = self.groups(s).clone();
        if groups.of(from).is_some() {
            groups.follow(from, to);
            self.hold_groups(groups);
        }
    }

    /// Forgets the change asked for once the settings have it, or once they
    /// have clearly not taken it and the activity strip says why.
    pub(super) fn settle_groups(&mut self, s: &UiState) {
        let Some(a) = &self.view.groups_asked else {
            return;
        };
        let saved = a.groups == s.me.project_groups;
        if !saved && a.at.elapsed() <= SAVE_WAIT {
            return;
        }
        self.view.groups_asked = None;
        let lists = |id| s.me.project_groups.lists(id);
        if !saved && !self.view.selected.is_some_and(lists) {
            self.view.selected = None;
        }
    }

    /// Has the list show the group of the project that shows, which the
    /// Dock's menu or a pull can have picked in another one.
    pub(super) fn show_its_group(&mut self, s: &UiState, id: ProjectId) {
        let groups = self.groups(s);
        if !groups.lists(id) {
            self.edit_groups(s, GroupEdit::Show(groups.of(id)));
        }
    }

    /// Swaps to a group, with the project that showed there last.
    pub(super) fn show_group(&mut self, s: &UiState, to: Option<Uuid>) {
        let from = self.groups(s).showing().map(|g| g.id);
        if from == to {
            return;
        }
        self.edit_groups(s, GroupEdit::Show(to));
        // Home stays, and shows the other group.
        if let Some(id) = self.view.selected {
            self.view.last_in_group.insert(from, id);
            let last = self.view.last_in_group.get(&to).copied();
            let shown = self.shown(s);
            let last = last.filter(|id| shown.iter().any(|p| p.id == *id));
            self.view.selected = last.or(shown.first().map(|p| p.id));
        }
        self.view.rename_project = None;
        // Ticks in a list that is out of sight would be transferred unseen.
        self.view.selection = None;
    }

    /// Moves `projects`, and shows the next one if they took the one that
    /// shows out of the list. `by_key` has the keyboard go there too.
    pub(super) fn send_to(&mut self, s: &UiState, projects: Vec<ProjectId>, to: To, by_key: bool) {
        let edit = match to {
            To::Group(to) => GroupEdit::Move(projects.clone(), to),
            To::Archive => GroupEdit::Create {
                id: Uuid::new_v4(),
                name: ARCHIVE.into(),
                projects: projects.clone(),
            },
            To::New => {
                self.view.sheet = Sheet::ProjectGroup(super::group_sheet::Draft::new(projects));
                return;
            }
        };
        self.move_out(s, edit, &projects, by_key);
    }

    /// `edit`, which takes `projects` out of the list that shows.
    pub(super) fn move_out(
        &mut self,
        s: &UiState,
        edit: GroupEdit,
        projects: &[ProjectId],
        by_key: bool,
    ) {
        let before: Vec<ProjectId> = self.shown(s).iter().map(|p| p.id).collect();
        self.edit_groups(s, edit);
        let left: Vec<ProjectId> = self.shown(s).iter().map(|p| p.id).collect();
        let next = next(&before, &left, projects);
        if self.view.selected.is_some_and(|id| !left.contains(&id)) {
            self.view.selected = next;
            self.view.rename_project = None;
        }
        if let Some(sel) = &mut self.view.selection {
            sel.ticked.retain(|id| !projects.contains(id));
        }
        self.view.row_focus = next.filter(|_| by_key);
    }

    /// The items that move `projects` to another group, for a menu.
    pub(super) fn move_items(
        &self,
        ui: &mut Ui,
        s: &UiState,
        projects: &[ProjectId],
    ) -> Option<To> {
        let groups = self.groups(s);
        let mut to = None;
        let all_in = |g: Option<Uuid>| projects.iter().all(|p| groups.of(*p) == g);
        let ids = std::iter::once((None, MAIN));
        let ids = ids.chain(groups.groups.iter().map(|g| (Some(g.id), g.name.as_str())));
        for (id, name) in ids {
            if !all_in(id) && ui.button(format!("Move to {name}")).clicked() {
                to = Some(To::Group(id));
            }
        }
        if groups.named(ARCHIVE).is_none() {
            let r = ui.button(format!("Move to {ARCHIVE}"));
            let about =
                "Keeps it out of this list until you swap to Archive with the list's title.";
            if tips::item(r, about).clicked() {
                to = Some(To::Archive);
            }
        }
        if ui.button("Move to new group…").clicked() {
            to = Some(To::New);
        }
        to
    }
}

/// Which of the rows `left` takes the place of the ones `gone`, all of them
/// once in `before`: the one that followed the last of them, or else the
/// last there is.
fn next(before: &[ProjectId], left: &[ProjectId], gone: &[ProjectId]) -> Option<ProjectId> {
    let last = before.iter().rposition(|id| gone.contains(id));
    let after = before.iter().skip(last.map_or(0, |at| at + 1));
    let mut after = after.filter(|id| left.contains(id));
    after.next().or(left.last()).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_after_the_ones_that_went_comes_next() {
        let ids: Vec<ProjectId> = (0..5).map(Uuid::from_u128).collect();
        let next = |gone: &[usize]| {
            let gone: Vec<ProjectId> = gone.iter().map(|i| ids[*i]).collect();
            let left = ids.iter().copied().filter(|id| !gone.contains(id));
            next(&ids, &left.collect::<Vec<_>>(), &gone)
        };
        assert_eq!(next(&[1]), Some(ids[2]));
        assert_eq!(next(&[1, 3]), Some(ids[4]));
        assert_eq!(next(&[3, 4]), Some(ids[2]), "the last one left");
        assert_eq!(next(&[0, 1, 2, 3, 4]), None);
    }
}
