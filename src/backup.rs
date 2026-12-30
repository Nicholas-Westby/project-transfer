//! Portable, versioned configuration. No private keys, API credentials,
//! project contents, run output, trust database or pending requests.
mod restore;
pub(crate) use restore::{finish, stage};

use crate::model::{
    InstanceId, InstanceSettings, Peer, Project, ProjectId, SharedCommand, groups::CommandOrder,
    project_groups::ProjectGroups,
};
use crate::secrets::Secret;
use crate::store::Store;
use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::io::{Read, Write};
use std::path::Path;

const FORMAT: &str = "project-transfer/configuration";
const VERSION: u32 = 1;
const LIMIT: u64 = 128 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Backup,
    Restore,
}

impl Operation {
    pub fn of(c: &crate::model::Command) -> Option<Self> {
        match crate::remote_commands::builtin(c)? {
            "backup" => Some(Self::Backup),
            "restore" => Some(Self::Restore),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Backup => "Backup",
            Self::Restore => "Restore",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Backup => {
                "Save all projects, commands and optional global settings to a new JSON file."
            }
            Self::Restore => {
                "Replace all projects, commands and optional global settings from a trusted backup."
            }
        }
    }
}

/// Non-window access is local and requires the same exclusive lock as the app.
pub(crate) fn offline(
    store: &Store,
    operation: Operation,
    path: &Path,
    settings: bool,
) -> anyhow::Result<String> {
    finish(store)?;
    match operation {
        Operation::Backup => {
            Archive::current(store, settings)?.export(store, path)?;
            Ok(format!("Saved the configuration to {}.", path.display()))
        }
        Operation::Restore => {
            stage(store, path, settings)?;
            let recovery = finish(store)?.context("Could not find the staged backup.")?;
            Ok(format!(
                "Restored the configuration. Previous configuration saved in {}.",
                recovery.display()
            ))
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Archive {
    format: String,
    version: u32,
    projects: Vec<Project>,
    shared_commands: Vec<SharedCommand>,
    // Groups belong to projects even when global preferences are skipped.
    command_order: BTreeMap<ProjectId, CommandOrder>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    project_ignores: BTreeMap<ProjectId, crate::ignore_rules::ProjectIgnores>,
    /// None in a backup from before there were any: a restore then leaves
    /// this computer's groups as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    project_groups: Option<ProjectGroups>,
    /// None in a backup from before there were any, which leaves this
    /// computer's as they are. As plain text, as saved values are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    secrets: Option<Vec<Secret>>,
    settings: Option<InstanceSettings>,
    fingerprints: BTreeMap<InstanceId, String>,
}

impl Archive {
    pub(crate) fn capture(
        mut settings: InstanceSettings,
        projects: Vec<Project>,
        shared_commands: Vec<SharedCommand>,
        secrets: Vec<Secret>,
        peers: &[Peer],
        include_settings: bool,
    ) -> Self {
        Self {
            format: FORMAT.into(),
            version: VERSION,
            projects,
            shared_commands,
            command_order: std::mem::take(&mut settings.command_order),
            project_ignores: std::mem::take(&mut settings.project_ignores),
            project_groups: Some(std::mem::take(&mut settings.project_groups)),
            secrets: Some(secrets),
            settings: include_settings.then_some(settings),
            fingerprints: peers
                .iter()
                .map(|p| (p.id, p.fingerprint.clone()))
                .collect(),
        }
    }

    fn current(store: &Store, settings: bool) -> anyhow::Result<Self> {
        Ok(Self::capture(
            store.load_or_create_instance()?,
            store.load_projects()?,
            store.load_shared_commands()?,
            store.load_secrets()?,
            &store.load_peers()?,
            settings,
        ))
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure!(
            self.format == FORMAT && self.version == VERSION,
            "Choose a supported Project Transfer backup."
        );
        let mut ids = HashSet::new();
        for project in &self.projects {
            ensure!(
                ids.insert(project.id),
                "A project occurs twice in the backup."
            );
            let mut folders = HashSet::new();
            ensure!(
                project.folders.iter().all(|f| folders.insert(f.id))
                    && folders.contains(&project.primary),
                "Check the primary folder and folder IDs in the backup."
            );
            let mut commands = HashSet::new();
            ensure!(
                project.commands.iter().all(|c| commands.insert(c.id)),
                "A command occurs twice in a project."
            );
        }
        let mut library = HashSet::new();
        ensure!(
            self.shared_commands.iter().all(|c| library.insert(c.id)),
            "A shared command occurs twice."
        );
        ensure!(
            self.command_order.values().all(CommandOrder::valid),
            "Check the command group names in the backup."
        );
        let all = self.secrets.as_deref().unwrap_or_default();
        let mut ids = HashSet::new();
        for s in all {
            let fine = ids.insert(s.id) && s.problem(all).is_none();
            ensure!(fine, "Check the shared secret {} in the backup.", s.name);
        }
        Ok(())
    }

    fn read(path: &Path) -> anyhow::Result<Self> {
        let file = std::fs::File::open(path)
            .with_context(|| format!("Could not open {}.", path.display()))?;
        ensure!(file.metadata()?.is_file(), "Choose a backup file.");
        let mut bytes = Vec::new();
        file.take(LIMIT + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= LIMIT, "The backup exceeds 128 MiB.");
        let saved: Self = serde_json::from_slice(&bytes)
            .context("Could not read the configuration. Choose a Project Transfer backup.")?;
        saved.validate()?;
        Ok(saved)
    }

    pub(crate) fn export(mut self, store: &Store, path: &Path) -> anyhow::Result<()> {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        ensure!(
            !dir.canonicalize()
                .context("Choose an existing backup folder.")?
                .starts_with(store.root().canonicalize()?),
            "Choose a backup folder outside Project Transfer's data folder."
        );
        // Only an internal rollback needs run confirmations or transfer
        // history. Include key fingerprints only for saved command grants.
        let mut grants = HashSet::new();
        for project in &mut self.projects {
            project.last_transfer = None;
            for c in &mut project.commands {
                c.last_run_hash = None;
                if let Some(r) = &c.remote {
                    grants.extend(r.computers.iter().copied());
                }
            }
        }
        self.fingerprints.retain(|id, _| grants.contains(id));
        if let Some(s) = &mut self.settings {
            s.last_started = None;
            s.last_peer = None;
        }
        self.save(path)
    }

    fn save(&self, path: &Path) -> anyhow::Result<()> {
        self.validate()?;
        let bytes = serde_json::to_vec_pretty(self)?;
        ensure!(
            bytes.len() as u64 <= LIMIT,
            "The configuration exceeds 128 MiB."
        );
        // Persist a complete, private file without replacing an existing
        // backup (or a file that appeared while the picker was open).
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temp = tempfile::NamedTempFile::new_in(dir)
            .context("Choose a writable folder for the backup.")?;
        temp.write_all(&bytes)?;
        temp.as_file().sync_all()?;
        temp.persist_noclobber(path).with_context(|| {
            format!(
                "Could not save {}. Choose a new file name in a writable folder.",
                path.display()
            )
        })?;
        Ok(())
    }
}
