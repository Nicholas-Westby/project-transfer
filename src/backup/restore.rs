//! Replace related files only while the single-copy lock is held and
//! listeners are down. A crash leaves the original snapshot in place
//! until all writes have succeeded.
use super::Archive;
use crate::store::Store;
use anyhow::Context;
use std::fs;
use std::path::{Path, PathBuf};

const PENDING: &str = "restore-pending.json";
const UNDO: &str = "restore-rollback.json";

/// Keep the exact data the user chose, even if the source file changes
/// or its drive becomes unavailable before the window closes.
pub(crate) fn stage(store: &Store, path: &Path, settings: bool) -> anyhow::Result<()> {
    let mut incoming = Archive::read(path)?;
    if !settings {
        incoming.settings = None;
    }
    incoming.save(&store.root().join(PENDING))
}

fn write(store: &Store, mut archive: Archive, restoring: bool) -> anyhow::Result<()> {
    let mut settings = match archive.settings {
        Some(s) => s,
        None if restoring => store.load_or_create_instance()?,
        None => anyhow::bail!("The recovery file has no global settings."),
    };
    settings.command_order = archive.command_order;
    settings.project_ignores = archive.project_ignores;
    if restoring {
        let here = store.load_or_create_instance()?;
        // A backup from before the project list had groups says nothing of them.
        settings.project_groups = archive.project_groups.unwrap_or(here.project_groups);
        // Never clone a machine's identity or trust a new key for a saved grant.
        settings.id = here.id;
        settings.port = here.port;
        settings.last_peer = here.last_peer;
        settings.last_started = None;
        if !settings.projects_folder.is_absolute() {
            settings.projects_folder = here.projects_folder;
        }
        let peers = store.load_peers()?;
        let secrets = match &archive.secrets {
            Some(all) => all.clone(),
            None => store.load_secrets()?,
        };
        for project in &mut archive.projects {
            project.last_transfer = None;
            for folder in &mut project.folders {
                if folder.local_path.as_ref().is_some_and(|p| !p.is_absolute()) {
                    folder.local_path = None;
                }
            }
            for c in &mut project.commands {
                c.last_run_hash = None;
                if let Some(remote) = &mut c.remote {
                    let known = |id: &_| secrets.iter().any(|s| s.id == *id);
                    remote.local.secrets.retain(known);
                    let paired = |id: &_| {
                        peers.iter().any(|p| {
                            p.id == *id && archive.fingerprints.get(id) == Some(&p.fingerprint)
                        })
                    };
                    remote.computers.retain(paired);
                    remote.with = remote.with.filter(paired);
                }
            }
        }
        crate::shared_commands::reconcile(&mut archive.projects, &mut archive.shared_commands);
        crate::chain::forget_gone(&mut archive.projects);
    } else {
        settings.project_groups = archive.project_groups.unwrap_or_default();
    }
    if let Some(secrets) = archive.secrets {
        store.save_secrets(&secrets)?;
    }
    store.save_shared_commands(&archive.shared_commands)?;
    store.save_projects(&archive.projects)?;
    store.save_instance(&settings)
}

fn rollback(store: &Store) -> anyhow::Result<()> {
    let undo = store.root().join(UNDO);
    write(store, Archive::parse(&undo)?, false)?;
    let pending = store.root().join(PENDING);
    if pending.try_exists()? {
        fs::remove_file(pending)?;
    }
    fs::remove_file(undo)?;
    Ok(())
}

/// How the restore went that waited. The configuration is whole after each
/// of these, so the app can open.
#[derive(Debug)]
pub(crate) enum Finished {
    /// None waited.
    Nothing,
    /// What it replaced is in this file.
    Restored(PathBuf),
    /// Why nothing was restored. It doesn't wait any more: it would fail
    /// the same way each time.
    Kept(anyhow::Error),
}

/// Called before every startup, including command-line operations.
pub(crate) fn finish(store: &Store) -> anyhow::Result<Finished> {
    let undo = store.root().join(UNDO);
    if undo.try_exists()? {
        rollback(store)
            .context("Could not recover the previous configuration after an interrupted restore")?;
    }
    let pending = store.root().join(PENDING);
    if !pending.try_exists()? {
        return Ok(Finished::Nothing);
    }
    let prepare = || {
        let incoming = Archive::read(&pending)?;
        // Kept as it is, whatever a backup is held to: the app has been
        // working with it.
        Archive::current(store, true)?.write(&undo)?;
        anyhow::Ok(incoming)
    };
    let incoming = match prepare() {
        Ok(incoming) => incoming,
        Err(error) => {
            fs::remove_file(pending)?;
            return Ok(Finished::Kept(error));
        }
    };
    let recovery = store
        .root()
        .join(format!("before-restore-{}.json", uuid::Uuid::new_v4()));
    let apply = || -> anyhow::Result<()> {
        fs::remove_file(pending)?;
        write(store, incoming, true)?;
        fs::rename(&undo, &recovery)?;
        Ok(())
    };
    if let Err(error) = apply() {
        rollback(store).context(
            "Could not recover the previous configuration. The data folder has it in \
             restore-rollback.json",
        )?;
        return Ok(Finished::Kept(error));
    }
    Ok(Finished::Restored(recovery))
}

#[test]
fn an_interrupted_restore_recovers_before_startup_and_does_not_retry() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_at(dir.path().to_owned()).unwrap();
    let original = store.load_or_create_instance().unwrap();
    let snapshot = Archive::current(&store, true).unwrap();
    snapshot.save(&store.root().join(UNDO)).unwrap();
    snapshot.save(&store.root().join(PENDING)).unwrap();
    std::fs::write(store.root().join("instance.json"), b"broken").unwrap();
    assert!(matches!(finish(&store).unwrap(), Finished::Nothing));
    assert_eq!(store.load_or_create_instance().unwrap(), original);
    assert!(!store.root().join(UNDO).exists());
    assert!(!store.root().join(PENDING).exists());
}

/// Or the app would not open until someone found the file.
#[test]
fn a_restore_that_cannot_be_made_is_given_up_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_at(dir.path().to_owned()).unwrap();
    let original = store.load_or_create_instance().unwrap();
    fs::write(store.root().join(PENDING), b"{}").unwrap();
    let Finished::Kept(why) = finish(&store).unwrap() else {
        panic!("it was restored");
    };
    assert!(format!("{why:#}").contains("missing field"), "{why:#}");
    assert!(matches!(finish(&store).unwrap(), Finished::Nothing));
    assert_eq!(store.load_or_create_instance().unwrap(), original);
}

/// What is here now is no backup that someone chose, so the rules for one
/// keep no restore from replacing it, or from going back to it.
#[test]
fn a_restore_replaces_what_no_backup_could_hold() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_at(dir.path().to_owned()).unwrap();
    store.load_or_create_instance().unwrap();
    let file = dir.path().join("backup.json");
    Archive::current(&store, true).unwrap().save(&file).unwrap();
    let odd = crate::secrets::Secret {
        id: uuid::Uuid::new_v4(),
        name: "not a variable".into(),
        value: "x".into(),
    };
    store.save_secrets(std::slice::from_ref(&odd)).unwrap();
    assert!(Archive::current(&store, true).unwrap().validate().is_err());
    let undo = store.root().join(UNDO);
    Archive::current(&store, true)
        .unwrap()
        .write(&undo)
        .unwrap();
    store.save_secrets(&[]).unwrap();
    assert!(matches!(finish(&store).unwrap(), Finished::Nothing));
    assert_eq!(store.load_secrets().unwrap(), [odd]);
    stage(&store, &file, true).unwrap();
    assert!(matches!(finish(&store).unwrap(), Finished::Restored(_)));
    assert!(store.load_secrets().unwrap().is_empty());
}
