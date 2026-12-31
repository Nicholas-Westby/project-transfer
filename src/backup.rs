//! Portable, versioned configuration. No private keys, API credentials,
//! project contents, run output, trust database or pending requests.
mod offline;
mod restore;
#[cfg(test)]
pub(crate) use offline::replace;
pub(crate) use offline::{is_named_by_day, new_file, restore, save};
pub(crate) use restore::{Finished, finish, stage};

use crate::model::{
    Command, InstanceId, InstanceSettings, Peer, Project, ProjectId, SharedCommand,
    groups::CommandOrder, project_groups::ProjectGroups,
};
use crate::secrets::Secret;
use crate::store::Store;
use anyhow::{Context, anyhow, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::io::{self, Read, Write};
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

    /// What the files hold while the app may be writing them, which it does
    /// one file at a time: read until nothing changed in between.
    fn settled(store: &Store, settings: bool) -> anyhow::Result<Self> {
        let mut was = serde_json::to_vec(&Self::current(store, settings)?)?;
        for _ in 0..20 {
            // Before the second look too, which could come between the same
            // two files as the first.
            std::thread::sleep(std::time::Duration::from_millis(50));
            let now = Self::current(store, settings)?;
            let bytes = serde_json::to_vec(&now)?;
            if bytes == was {
                return Ok(now);
            }
            was = bytes;
        }
        anyhow::bail!("Project Transfer kept saving changes meanwhile. Run this again.")
    }

    /// "12 projects, 48 commands and the settings".
    fn holds(&self, settings: bool) -> String {
        let counted = |n: usize, one: &str| match n {
            1 => format!("1 {one}"),
            n => format!("{} {one}s", crate::units::count(n)),
        };
        let live = |p: &Project| p.commands.iter().filter(|c| !c.deleted).count();
        let commands = self.projects.iter().map(live).sum();
        let secrets = self.secrets.as_ref().map_or(0, Vec::len);
        let mut all = vec![
            counted(self.projects.len(), "project"),
            counted(commands, "command"),
        ];
        if secrets > 0 {
            all.push(counted(secrets, "shared secret"));
        }
        if settings && self.settings.is_some() {
            all.push("the settings".into());
        }
        let last = all.pop().unwrap_or_default();
        format!("{} and {last}", all.join(", "))
    }

    /// Whether anyone who reads it reads values that a command here gets.
    fn tells_values(&self) -> bool {
        let local = |c: &Command| {
            c.remote
                .as_ref()
                .is_some_and(|r| !r.local.values.is_empty())
        };
        self.secrets.as_ref().is_some_and(|s| !s.is_empty())
            || self.projects.iter().any(|p| p.commands.iter().any(local))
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
        let saved = Self::parse(path)?;
        saved.validate()?;
        Ok(saved)
    }

    /// `read` without the rules for a chosen file, for the copy the app
    /// keeps of its own configuration.
    fn parse(path: &Path) -> anyhow::Result<Self> {
        let file = std::fs::File::open(path)
            .with_context(|| format!("Could not open {}", path.display()))?;
        ensure!(file.metadata()?.is_file(), "Choose a backup file.");
        let mut bytes = Vec::new();
        file.take(LIMIT + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= LIMIT, "The backup exceeds 128 MiB.");
        serde_json::from_slice(&bytes)
            .context("This file isn't a Project Transfer backup, or not a whole one")
    }

    pub(crate) fn export(self, store: &Store, path: &Path) -> anyhow::Result<()> {
        let dir = folder_of(path).canonicalize();
        let dir = dir.map_err(|e| unsaved(path, &e))?;
        ensure!(
            !dir.starts_with(store.root().canonicalize()?),
            "Choose a backup folder outside Project Transfer's data folder."
        );
        self.kept(path)
    }

    /// `export` to a place that its user didn't choose, which can be in the
    /// data folder.
    pub(crate) fn kept(mut self, path: &Path) -> anyhow::Result<()> {
        // Only an internal rollback needs run confirmations or transfer
        // history. Include key fingerprints only for saved command grants.
        let mut grants = HashSet::new();
        for project in &mut self.projects {
            project.last_transfer = None;
            for c in &mut project.commands {
                c.last_run_hash = None;
                if let Some(r) = &c.remote {
                    grants.extend(r.computers.iter().chain(&r.with).copied());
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
        self.write(path)
    }

    fn write(&self, path: &Path) -> anyhow::Result<()> {
        let bytes = serde_json::to_vec_pretty(self)?;
        ensure!(
            bytes.len() as u64 <= LIMIT,
            "The configuration exceeds 128 MiB."
        );
        // Persist a complete, private file without replacing an existing
        // backup (or a file that appeared while the picker was open).
        let temp = tempfile::NamedTempFile::new_in(folder_of(path));
        let mut temp = temp.map_err(|e| unsaved(path, &e))?;
        let written = temp.write_all(&bytes);
        let written = written.and_then(|()| temp.as_file().sync_all());
        written.map_err(|e| unsaved(path, &e))?;
        crate::new_file::persist(temp, path).map_err(|e| unsaved(path, &e.error))
    }
}

fn folder_of(path: &Path) -> &Path {
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty());
    dir.unwrap_or(Path::new("."))
}

/// Why there is no backup at `path`.
fn unsaved(path: &Path, e: &io::Error) -> anyhow::Error {
    let dir = folder_of(path).display();
    let path = path.display();
    match e.kind() {
        io::ErrorKind::AlreadyExists => {
            anyhow!("{path} is there already. Choose another name for the backup.")
        }
        io::ErrorKind::NotFound => {
            anyhow!("There is no folder {dir}. Choose another one for the backup.")
        }
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => {
            anyhow!("There is no room left for {path}. Choose a folder on another disk for it.")
        }
        _ => anyhow!("Could not save {path}. Choose a folder that you can write in. {e}"),
    }
}

#[test]
fn a_full_disk_is_named_as_the_reason() {
    let full = io::Error::from(io::ErrorKind::StorageFull);
    let said = unsaved(Path::new("stick/plans.json"), &full).to_string();
    let want =
        "There is no room left for stick/plans.json. Choose a folder on another disk for it.";
    assert_eq!(said, want);
}
