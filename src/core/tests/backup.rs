use super::paired::{id, pair};
use super::*;
use crate::backup::Operation::{Backup, Restore};
use crate::command_text::CommandText;
use crate::model::groups::{CommandOrder, Group, Row};
use crate::remote_commands;
use std::fs;

#[test]
fn a_single_file_restores_every_project_library_groups_and_grants() {
    let (me, other) = (Fixture::new(), Fixture::new());
    pair(&me, &other, None, None);
    let project = me.create("Garden", "garden").id;
    me.act(Action::AddCommandFor(
        project,
        CommandText::new("Build", "echo build"),
        vec![id(&other)],
        true,
    ));
    let command = me.project().commands[0].id;
    let mut test = CommandText::new("Test", "echo ok");
    test.minimum_s = std::num::NonZeroU32::new(90);
    me.act(Action::AddSharedCommand(project, test));
    let order = CommandOrder {
        groups: vec![Group {
            depth: 0,
            folded: true,
            name: "Bot commands".into(),
            color: 2,
            rows: vec![Row::Here(command)],
        }],
        ..Default::default()
    };
    me.act(Action::OrderCommands(project, order.clone()));
    for op in [Backup, Restore] {
        me.act(Action::ConfigurationCommand(project, None, op, "".into()));
        let c = me.project().commands.last().unwrap().clone();
        assert_eq!(c.description, op.description());
        me.act(Action::AllowRemoteRuns(project, c.id, vec![id(&other)]));
        assert_eq!(
            remote_commands::offered(&[me.project()], id(&other)).len(),
            1
        );
    }
    me.act(Action::CreateProject {
        name: "Second".into(),
        folder: me.folder("second"),
    });
    let old = me.core.state().me.clone();
    let path = me.dir.path().join("all projects ü.json");
    me.act(Action::Backup(path.clone(), true));
    let bytes = fs::read(&path).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
    }
    me.act(Action::Rename("New name".into()));
    me.act(Action::DeleteCommand(project, command));
    me.act(Action::OrderCommands(project, CommandOrder::default()));
    me.act(Action::Backup(path.clone(), true));
    assert_eq!(bytes, fs::read(&path).unwrap(), "never overwrite");
    me.act(Action::Restore(path.clone(), true));
    assert!(me.core.state().restore_on_restart);
    fs::remove_file(path).unwrap();
    drop(me.core);
    let dir = me.dir.path();
    let reopened = AppCore::start_with(store_in(dir), None, opts(dir)).unwrap();
    let s = reopened.state();
    assert_eq!(s.me.name, old.name);
    assert_eq!(s.me.id, old.id);
    assert_eq!(s.me.command_order[&project], order);
    assert_eq!(s.projects.len(), 2);
    assert_eq!(s.shared_commands.len(), 1);
    let p = s.project(project).unwrap();
    assert_eq!(p.commands.len(), 4);
    assert_eq!(p.commands[1].linked_to, Some(s.shared_commands[0].id));
    assert_eq!(p.commands[1].minimum_s, std::num::NonZeroU32::new(90));
    assert_eq!(s.shared_commands[0].text().minimum_s, None);
    let offered = remote_commands::offered(&s.projects, id(&other));
    assert_eq!(offered.len(), 1);
    assert!(offered[0].gated);
    assert!(fs::read_dir(dir.join("home")).unwrap().flatten().any(|e| {
        e.file_name()
            .to_string_lossy()
            .starts_with("before-restore-")
    }));
}

#[test]
fn a_new_computer_keeps_its_identity_and_imports_no_trust() {
    let (me, other) = (Fixture::new(), Fixture::new());
    pair(&me, &other, None, None);
    let p = me.create("Garden", "garden").id;
    me.act(Action::AddCommandFor(
        p,
        CommandText::new("Build", "echo ok"),
        vec![id(&other)],
        false,
    ));
    let file = me.dir.path().join("saved.json");
    me.act(Action::Backup(file.clone(), true));
    let target = tempfile::tempdir().unwrap();
    let store = store_in(target.path());
    let local = store.load_or_create_instance().unwrap();
    crate::backup::replace(&store, &file, false).unwrap();
    let restored = store.load_or_create_instance().unwrap();
    assert_eq!(restored, local);
    assert!(store.load_peers().unwrap().is_empty());
    let project = store.load_projects().unwrap().pop().unwrap();
    assert!(remote_commands::kept_here(&project.commands[0]));
    assert!(!remote_commands::runs_for_others(&project.commands[0]));
}

#[test]
fn invalid_backups_never_close_the_window_or_change_configuration() {
    let me = Fixture::new();
    let project = me.create("Garden", "garden");
    let file = me.dir.path().join("example.json");
    me.act(Action::Backup(file.clone(), false));
    let mut saved: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert!(saved["settings"].is_null());
    for invalid in [
        serde_json::json!({}),
        {
            saved["version"] = 200.into();
            saved.clone()
        },
        {
            saved["version"] = 1.into();
            saved["projects"][0]["folders"] = serde_json::json!([]);
            saved
        },
    ] {
        fs::write(&file, invalid.to_string()).unwrap();
        me.act(Action::Restore(file.clone(), true));
        assert!(!me.core.state().restore_on_restart);
        assert_eq!(me.store().load_projects().unwrap(), vec![project.clone()]);
    }
}

#[test]
fn project_ignores_survive_a_backup_that_skips_settings() {
    use crate::ignore_rules::{Conditional, ProjectIgnores};
    let me = Fixture::new();
    let id = me.create("Garden", "garden").id;
    let list = ProjectIgnores {
        patterns: vec!["exports/".into()],
        conditional: vec![Conditional::new("bin/", "*.csproj")],
    };
    me.act(Action::SetProjectIgnores(id, list.clone()));
    let file = me.dir.path().join("garden.json");
    me.act(Action::Backup(file.clone(), false));
    let target = tempfile::tempdir().unwrap();
    let store = store_in(target.path());
    let mut local = store.load_or_create_instance().unwrap();
    local
        .conditional_ignores
        .push(Conditional::new("target/", "Cargo.toml"));
    store.save_instance(&local).unwrap();
    crate::backup::replace(&store, &file, false).unwrap();
    let restored = store.load_or_create_instance().unwrap();
    assert_eq!(restored.conditional_ignores, local.conditional_ignores);
    assert_eq!(restored.project_ignores[&id], list);
}

/// Two chains can each be at a backup, and each says the name of its own.
#[tokio::test(flavor = "multi_thread")]
async fn backups_that_chains_make_at_once_are_files_of_their_own() {
    let me = Fixture::new();
    me.create("Garden", "garden");
    let core = &me.core.core;
    let made = || core.back_up_for_chain();
    let (a, b, c, d) = tokio::join!(made(), made(), made(), made());
    let all = [a, b, c, d].map(|path| path.unwrap());
    let names: std::collections::HashSet<_> = all.iter().collect();
    assert_eq!(names.len(), 4, "{all:?}");
    assert!(all.iter().all(|path| path.is_file()), "{all:?}");
    // The last of a day has the highest number, also once one is gone.
    let folder = all[0].parent().unwrap();
    let next = crate::backup::new_file(folder);
    fs::remove_file(all.iter().min().unwrap()).unwrap();
    assert_eq!(crate::backup::new_file(folder), next);
    assert!(next.to_str().unwrap().ends_with("-5.json"), "{next:?}");
}
