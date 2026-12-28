//! The groups of the project list: a project's menu, the menu under the
//! list's title, the sheet that names a group and a group with nothing in it.

use super::{FakeBackend, shot};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::model::project_groups::{ARCHIVE, GroupEdit};
use std::path::Path;
use std::sync::Arc;
use uuid::Uuid;

const GROUP: Uuid = Uuid::from_u128(90);

fn archived() -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(|s| {
        let edit = GroupEdit::Create {
            id: GROUP,
            name: ARCHIVE.into(),
            projects: vec![s.projects[1].id],
        };
        s.me.project_groups.apply(edit).unwrap();
    });
    f
}

pub fn all(dir: &Path) {
    shot(dir, "19c-project-menu", FakeBackend::seeded(), |h| {
        let mut rows = h.get_all_by_role_and_label(Role::Button, "garden-planner");
        rows.find(|n| n.rect().right() < 260.)
            .expect("the project's row")
            .click_secondary();
    });
    shot(dir, "19d-group-menu", archived(), |h| {
        h.get_by_label("Main, project group").click();
    });
    shot(dir, "19e-new-group", archived(), |h| {
        h.get_by_label("Main, project group").click();
        h.run_ok();
        h.get_by_label("New group…").click();
        h.run_ok();
        h.get_by_label("Name of the group").type_text("Archive");
    });
    let manage = |h: &mut egui_kittest::Harness<'static, project_transfer::ui::App>| {
        h.get_by_label("Main, project group").click();
        h.run_ok();
        h.get_by_label("Manage groups…").click();
        h.run_ok();
    };
    shot(dir, "19g-manage-groups", archived(), manage);
    super::shot_at(
        dir,
        "19h-manage-groups-small",
        archived(),
        super::super::SMALLEST,
        manage,
    );
    shot(dir, "19i-home-groups", archived(), super::super::home);
    let f = archived();
    f.update(|s| {
        let edits = [
            GroupEdit::Move(vec![s.projects[1].id], None),
            GroupEdit::Show(Some(GROUP)),
        ];
        for edit in edits {
            s.me.project_groups.apply(edit).unwrap();
        }
    });
    shot(dir, "19f-empty-group", f, |_| {});
}
