//! The groups of the project list: a project's menu, the menu under the
//! list's title, the sheet that names a group and a group with nothing in it.

use super::{FakeBackend, shot};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::model::ThemeChoice;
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
            into: None,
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
    in_groups(dir);
}

/// Groups inside groups.
fn in_groups(dir: &Path) {
    let nested = |light: bool| {
        let f = FakeBackend::seeded();
        f.update(|s| {
            super::super::nested::project_groups(s);
            if light {
                s.me.theme = ThemeChoice::Light;
            }
        });
        f
    };
    shot(dir, "19j-nested-groups", nested(false), |_| {});
    let folded = nested(true);
    folded.update(|s| {
        let clients = super::super::nested::group(2);
        let edit = GroupEdit::Fold(clients, true);
        s.me.project_groups.apply(edit).unwrap();
    });
    shot(dir, "19k-nested-home-light", folded, super::super::home);
    shot(dir, "19l-nested-menu", nested(false), |h| {
        h.get_by_label("Work, project group").click();
    });
    let manage = |h: &mut egui_kittest::Harness<'static, project_transfer::ui::App>| {
        h.get_by_label("Work, project group").click();
        h.run_ok();
        h.get_by_label("Manage groups…").click();
        h.run_ok();
    };
    let deep = || {
        let f = FakeBackend::seeded();
        f.update(super::super::nested::deep);
        f
    };
    shot(dir, "19p-deep-groups", deep(), |_| {});
    super::shot_at(dir, "19q-deep-manage-450x300", deep(), [450., 300.], |h| {
        for name in ["Work, project group", "Manage groups…", "Berlin (2)"] {
            h.get_by_label(name).click_accesskit();
            h.run_ok();
        }
        h.get_by_label("Tick all").scroll_to_me();
    });
    shot(dir, "19m-nested-manage", nested(false), manage);
    super::shot_at(
        dir,
        "19n-nested-manage-small",
        nested(false),
        super::super::SMALLEST,
        manage,
    );
    shot(dir, "19o-nested-new-group", nested(false), |h| {
        manage(h);
        h.get_all_by_label("New group…").last().unwrap().click();
        h.run_ok();
        h.get_by_label("Top level, what the new group is inside")
            .click();
    });
}
