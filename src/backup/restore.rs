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
                    remote.computers.retain(|id| {
                        peers.iter().any(|p| {
                            p.id == *id && archive.fingerprints.get(id) == Some(&p.fingerprint)
                        })
                    });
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
    write(store, Archive::read(&undo)?, false)?;
    let pending = store.root().join(PENDING);
    if pending.try_exists()? {
        fs::remove_file(pending)?;
    }
    fs::remove_file(undo)?;
    Ok(())
}

/// Called before every startup, including command-line operations.
pub(crate) fn finish(store: &Store) -> anyhow::Result<Option<PathBuf>> {
    let undo = store.root().join(UNDO);
    if undo.try_exists()? {
        rollback(store).context(
            "Could not recover the previous configuration after an interrupted restore.",
        )?;
    }
    let pending = store.root().join(PENDING);
    if !pending.try_exists()? {
        return Ok(None);
    }
    let incoming = Archive::read(&pending)?;
    let before = Archive::current(store, true)?;
    let recovery = store
        .root()
        .join(format!("before-restore-{}.json", uuid::Uuid::new_v4()));
    before.save(&undo)?;
    let apply = || -> anyhow::Result<()> {
        fs::remove_file(pending)?;
        write(store, incoming, true)?;
        fs::rename(&undo, &recovery)?;
        Ok(())
    };
    if let Err(error) = apply() {
        rollback(store).context("Could not recover the previous configuration. Keep restore-rollback.json and check the data folder.")?;
        return Err(error.context("Restore failed. The previous configuration was recovered."));
    }
    Ok(Some(recovery))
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
    assert!(finish(&store).unwrap().is_none());
    assert_eq!(store.load_or_create_instance().unwrap(), original);
    assert!(!store.root().join(UNDO).exists());
    assert!(!store.root().join(PENDING).exists());
}
