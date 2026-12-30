//! Shared secrets: kept in a file of their own, given to the commands that
//! their user added them to, and in a backup.

use super::*;
use crate::command_text::CommandText;
use crate::model::{CommandId, ProjectId};
use crate::secrets::{self, Secret, SecretId, read_as};

fn secret(name: &str, value: &str) -> Secret {
    Secret {
        id: SecretId::new_v4(),
        name: name.into(),
        value: value.into(),
    }
}

/// A project with a command that prints the variable `TOKEN`, twice.
fn two_that_print(f: &Fixture) -> (ProjectId, [CommandId; 2]) {
    let id = f.create("Garden", "garden").id;
    for label in ["One", "Two"] {
        let line = format!("echo \"got {}.\"", read_as("TOKEN"));
        f.act(Action::AddCommand(id, CommandText::new(label, line)));
    }
    let all = f.project().commands;
    (id, [all[0].id, all[1].id])
}

/// What a run of `command` printed.
fn printed(core: &AppCore, (project, command): (ProjectId, CommandId)) -> String {
    let hash = {
        let s = core.state();
        let mut all = s.project(project).unwrap().commands.iter();
        crate::commands::command_hash(all.find(|c| c.id == command).unwrap())
    };
    let (values, files) = (Vec::new(), Vec::new());
    core.act(Action::RunCommand(
        project,
        command,
        Some(hash),
        values,
        files,
    ));
    core.settle();
    wait_until(core, "the run", |s| {
        let run = s.command_runs.get(&command);
        run.is_some_and(|r| r.status != RunStatus::Running)
    });
    let s = core.state();
    let lines = s.command_runs[&command].lines.iter();
    lines.map(|l| l.text.clone()).collect()
}

#[test]
fn only_the_commands_it_was_added_to_get_a_secret() {
    let mut f = Fixture::new();
    let (id, [one, two]) = two_that_print(&f);
    let token = secret("TOKEN", "s3cret");
    f.act(Action::SaveSecret(token.clone(), Some(vec![(id, one)])));
    assert!(f.last_activity().text.ends_with("1 command gets it."));
    assert_eq!(printed(&f.core, (id, one)), "got s3cret.");
    assert_eq!(printed(&f.core, (id, two)), "got .");

    // Its value is changed in one place, and who gets it stays.
    let changed = Secret {
        value: "n3w".into(),
        ..token.clone()
    };
    f.act(Action::SaveSecret(changed.clone(), None));
    assert_eq!(printed(&f.core, (id, one)), "got n3w.");

    // It lasts over a restart.
    let home = f.dir.path().to_owned();
    f.core = AppCore::start_with(store_in(&home.join("other")), None, opts(&home)).unwrap();
    let again = AppCore::start_with(f.store(), None, opts(&home)).unwrap();
    assert_eq!(again.state().secrets, [changed]);
    assert_eq!(printed(&again, (id, one)), "got n3w.");

    again.act(Action::DeleteSecret(token.id));
    again.settle();
    assert!(again.state().secrets.is_empty());
    assert!(secrets::users(&again.state().projects, token.id).is_empty());
    assert_eq!(printed(&again, (id, one)), "got .");
}

#[test]
fn a_name_in_use_or_an_empty_value_is_not_saved() {
    let f = Fixture::new();
    f.act(Action::SaveSecret(secret("TOKEN", "a"), None));
    for bad in [secret("token", "b"), secret("KEY", ""), secret("PATH", "c")] {
        f.act(Action::SaveSecret(bad, None));
        let said = f.last_activity();
        assert!(
            said.text.starts_with("The secret was not saved."),
            "{said:?}"
        );
    }
    assert_eq!(f.store().load_secrets().unwrap().len(), 1);
}

/// The sheet of a command can still have one ticked that Settings deleted
/// meanwhile. Saved so, the command would stay on this computer for a
/// secret that no list shows.
#[test]
fn a_command_saved_with_a_secret_that_is_gone_keeps_nothing_of_it() {
    let f = Fixture::new();
    let (id, [one, _]) = two_that_print(&f);
    let token = secret("TOKEN", "s3cret");
    f.act(Action::SaveSecret(token.clone(), Some(vec![(id, one)])));
    let mut text = f.project().commands[0].text();
    f.act(Action::DeleteSecret(token.id));
    assert_eq!(text.local.secrets, [token.id]);
    text.label = "First".into();
    f.act(Action::EditCommand(id, one, text));
    let c = &f.project().commands[0];
    assert_eq!(c.label, "First");
    assert!(c.local().empty(), "{:?}", c.remote);
}

#[cfg(unix)]
#[test]
fn only_its_user_reads_the_file() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    f.act(Action::SaveSecret(secret("TOKEN", "a"), None));
    let path = f.store().root().join("shared-secrets.json");
    let mode = std::fs::metadata(path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

/// Restored with the commands that get them. A backup from before there
/// were any leaves the ones here.
#[test]
fn a_backup_has_the_secrets_and_who_gets_them() {
    let mut f = Fixture::new();
    let (id, [one, _]) = two_that_print(&f);
    let token = secret("TOKEN", "s3cret");
    f.act(Action::SaveSecret(token.clone(), Some(vec![(id, one)])));
    let path = f.dir.path().join("backup.json");
    f.act(Action::Backup(path.clone(), false));
    f.act(Action::DeleteSecret(token.id));
    f.act(Action::SaveSecret(secret("OTHER", "x"), None));

    let mut restored = |path: &Path| {
        f.act(Action::Restore(path.to_owned(), false));
        let home = f.dir.path().to_owned();
        f.core = AppCore::start_with(store_in(&home.join("other")), None, opts(&home)).unwrap();
        f.core = AppCore::start_with(f.store(), None, opts(&home)).unwrap();
        let s = f.core.state();
        (
            s.secrets.clone(),
            secrets::users(&s.projects, token.id).len(),
        )
    };
    assert_eq!(restored(&path), (vec![token.clone()], 1));

    let text = std::fs::read_to_string(&path).unwrap();
    let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
    old.as_object_mut().unwrap().remove("secrets");
    let before = path.with_file_name("before.json");
    std::fs::write(&before, old.to_string()).unwrap();
    // The commands that name one that is here go on getting it.
    assert_eq!(restored(&before), (vec![token.clone()], 1));
}
