//! The shared commands: their rows, the add sheet's list, and the sheets
//! and confirmation that edit and delete them.

use super::{FakeBackend, shot};
use crate::ui_support::remote::LAPTOP;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;

/// The seeded state with two shared commands, Release linked in both
/// projects, so the rows, the add sheet and the edit sheets show them.
fn with_shared_commands() -> Arc<FakeBackend> {
    use project_transfer::model::{Command, Os, SharedCommand};
    let release = SharedCommand {
        local: None,
        id: uuid::Uuid::from_u128(40),
        label: "Release".into(),
        line: "./release.sh --notes \"$INPUT_RELEASE_NOTES\"".into(),
        description: "Tags the release and publishes it with your notes.".into(),
        input_types: Vec::new(),
        created_on: Os::MacOs,
        updated_at_ms: 1,
        deleted: false,
    };
    let deps = SharedCommand {
        local: None,
        id: uuid::Uuid::from_u128(43),
        label: "Restore packages".into(),
        line: "dotnet restore".into(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::Windows,
        ..release.clone()
    };
    let f = FakeBackend::seeded();
    f.update(|s| {
        for (n, p) in s.projects.iter_mut().enumerate() {
            p.commands.push(Command {
                id: uuid::Uuid::from_u128(41 + n as u128),
                label: release.label.clone(),
                line: release.line.clone(),
                description: release.description.clone(),
                input_types: Vec::new(),
                created_on: release.created_on,
                updated_at_ms: release.updated_at_ms,
                deleted: false,
                chain: None,
                last_run_hash: None,
                linked_to: Some(release.id),
                remote: None,
            });
        }
        s.shared_commands = vec![release, deps];
    });
    f
}

pub fn all(dir: &Path) {
    use project_transfer::backup::Operation::{Backup, Restore};
    let local = FakeBackend::seeded();
    local.update(|s| {
        for op in [Backup, Restore] {
            s.projects[0]
                .commands
                .insert(0, project_transfer::remote_commands::configuration(op, 0));
        }
    });
    shot(dir, "16-configuration", local.clone(), |_| {});
    for (name, button) in [
        ("16-backup", "Run Backup"),
        ("16-restore", "Run Restore"),
        ("16-edit-backup", "Edit Backup"),
    ] {
        shot(dir, name, local.clone(), |h| {
            h.get_by_label(button).click_accesskit()
        });
    }
    shot(dir, "16-add-backup", FakeBackend::seeded(), |h| {
        for label in ["Add command", "Built-in commands", "Backup"] {
            h.get_by_label(label).click_accesskit();
            h.run_ok();
        }
    });
    let history = FakeBackend::seeded();
    history.update(crate::ui_support::remote::history);
    shot(dir, "16-history", history.clone(), |h| {
        h.get_by_label("History of Install git hooks")
            .click_accesskit();
        h.run_ok();
        h.get_by_label_contains("Show inputs for run 2")
            .click_accesskit();
    });
    shot(dir, "16-history-output", history.clone(), |h| {
        h.get_by_label("History of Install git hooks")
            .click_accesskit();
        h.run_ok();
        h.get_by_label_contains("Show output for run 2")
            .click_accesskit();
    });
    shot(dir, "16-history-clear", history.clone(), |h| {
        h.get_by_label("History of Install git hooks")
            .click_accesskit();
        h.run_ok();
        h.get_by_label("Clear history").click_accesskit();
    });
    super::shot_at(dir, "16-history-filter", history, [1100., 1050.], |h| {
        h.get_by_label("Collapse all command output")
            .click_accesskit();
        h.run_ok();
        let field = h.get_by_label("Search commands");
        field.focus();
        field.type_text("hooks");
    });
    let narrow = FakeBackend::seeded();
    narrow.update(crate::ui_support::remote::history);
    super::shot_at(
        dir,
        "16-history-narrow",
        narrow.clone(),
        [450., 300.],
        |h| {
            h.get_by_label("History of Install git hooks")
                .click_accesskit();
            h.run_ok();
            h.get_by_label_contains("Show inputs for run 2")
                .click_accesskit();
        },
    );
    super::shot_at(
        dir,
        "16-history-output-narrow",
        narrow.clone(),
        [450., 300.],
        |h| {
            h.get_by_label("History of Install git hooks")
                .click_accesskit();
            h.run_ok();
            h.get_by_label_contains("Show output for run 1")
                .click_accesskit();
        },
    );
    super::shot_at(dir, "16-history-search-narrow", narrow, [450., 300.], |h| {
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
        h.run_ok();
        h.get_by_label("Search commands").type_text("git");
    });
    let approval = FakeBackend::seeded();
    approval.update(|s| {
        let p = &s.projects[0];
        let mut a =
            project_transfer::core::Approval::new(s.peers[0].peer.id, "Laptop", p, &p.commands[0]);
        a.inputs.push(("INPUT_VERSION".into(), "1.0".into()));
        s.approvals.push(a.into());
    });
    shot(dir, "16-approval", approval, |_| {});
    let prompt = FakeBackend::seeded();
    prompt.update(|s| {
        s.command_runs.values_mut().next().unwrap().input =
            Some(project_transfer::commands::Replies::new(std::io::sink()));
    });
    super::shot_at(dir, "16-command-input", prompt, [1100., 1100.], |_| {});
    let grouped = with_shared_commands();
    grouped.update(|s| {
        use project_transfer::model::groups::{Group, Row};
        let p = &s.projects[0];
        let order = s.me.command_order.entry(p.id).or_default();
        for (n, name) in ["Frequent commands", "Bot commands"]
            .into_iter()
            .enumerate()
        {
            order.groups.push(Group {
                name: name.into(),
                color: n,
                rows: vec![Row::Here(p.commands[n].id)],
            });
        }
    });
    super::shot_at(dir, "16-organized", grouped.clone(), [1100., 960.], |_| {});
    shot(dir, "16-organize", grouped, |h| {
        h.get_by_label("Organize").click_accesskit()
    });
    let open_list = |h: &mut Harness<'static, App>| {
        h.get_by_label("Add command").click_accesskit();
        h.run_ok();
        h.get_by_label("Shared commands").click_accesskit();
        h.run_ok();
    };
    // Tall enough that the linked row, last in the list, is on screen.
    let mut h = super::window(with_shared_commands(), [1100.0, 1000.0]);
    h.run_ok();
    h.get_by_label_contains("Shared, ").hover();
    h.run_ok();
    super::finish(dir, "16b-command-rows-shared", &mut h);
    shot(dir, "16c-add-from-shared", with_shared_commands(), |h| {
        open_list(h);
        h.get_by_label("Restore packages").click_accesskit();
    });
    shot(
        dir,
        "16d-add-shared-linked-here",
        with_shared_commands(),
        |h| {
            open_list(h);
            h.get_by_label("Release").click_accesskit();
        },
    );
    shot(
        dir,
        "16e-edit-shared-from-list",
        with_shared_commands(),
        |h| {
            open_list(h);
            h.get_by_label("Edit shared command Release")
                .click_accesskit();
        },
    );
    shot(dir, "16f-delete-shared", with_shared_commands(), |h| {
        open_list(h);
        h.get_by_label("Delete shared command Release")
            .click_accesskit();
    });
    shot(
        dir,
        "16g-edit-linked-command",
        with_shared_commands(),
        |h| {
            h.get_by_label("Edit Release").click_accesskit();
        },
    );
    shot(dir, "16h-new-command-share", with_shared_commands(), |h| {
        h.get_by_label("Add command").click_accesskit();
        h.run_ok();
        h.get_by_label("Share with other projects")
            .click_accesskit();
    });
    let light = with_shared_commands();
    light.update(|s| s.me.theme = ThemeChoice::Light);
    shot(dir, "16i-add-from-shared-light", light, |h| {
        open_list(h);
        h.get_by_label("Restore packages").click_accesskit();
    });
    // Release runs for the laptop through its link in the other project,
    // whose boxes neither of its edit sheets shows.
    let elsewhere = || {
        let f = with_shared_commands();
        f.update(|s| {
            let link = uuid::Uuid::from_u128(42);
            let c = s.projects[1].commands.iter_mut().find(|c| c.id == link);
            project_transfer::remote_commands::allow(c.unwrap(), &[LAPTOP], 2);
        });
        f
    };
    shot(dir, "16o-edit-linked-runs-elsewhere", elsewhere(), |h| {
        h.get_by_label("Edit Release").click_accesskit();
        h.run_ok();
        h.get_by_label_contains("Saving lets other computers")
            .scroll_to_me();
    });
    shot(dir, "16p-edit-shared-runs-elsewhere", elsewhere(), |h| {
        open_list(h);
        h.get_by_label("Edit shared command Release")
            .click_accesskit();
    });
    // A name longer than other computers show: one typed now, and one that
    // was there before.
    let called = "Build the site and put it on the preview server, then post its address to the \
                  team's channel for them to read";
    let too_long = with_shared_commands();
    shot(dir, "16q-name-too-long", too_long, |h| {
        h.get_by_label("Edit Install git hooks").click_accesskit();
        h.run_ok();
        let label = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Label");
        label.focus();
        label.type_text(called);
    });
    let was = with_shared_commands();
    was.update(|s| {
        s.me.theme = ThemeChoice::Light;
        s.projects[0].commands[0].label = called.into();
    });
    shot(dir, "16r-name-longer-before-light", was, |h| {
        h.get_by_label(&format!("Edit {called}")).click_accesskit();
    });
}
