//! Reads and writes the files in the data home.

use crate::model::{
    Baselines, InstanceSettings, Peer, Project, ProjectId, ProjectSort, SharedCommand, ThemeChoice,
};
use crate::secrets::Secret;
use anyhow::Context;
use serde::{Serialize, de::DeserializeOwned};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Store {
    pub recovery: crate::recovery::History,
    root: PathBuf,
}

/// Where the data home is unless `PROJECT_TRANSFER_HOME` says otherwise.
pub fn default_root() -> Option<PathBuf> {
    // The local folder on Windows, not the roaming one: the identity in here
    // belongs to this computer and must never follow the user to another.
    directories::BaseDirs::new().map(|b| b.data_local_dir().join("Project Transfer"))
}

/// The data home in use: `PROJECT_TRANSFER_HOME` when set, else the default.
pub fn chosen_root() -> Option<PathBuf> {
    match std::env::var_os("PROJECT_TRANSFER_HOME") {
        Some(p) if !p.is_empty() => Some(PathBuf::from(p)),
        _ => default_root(),
    }
}

impl Store {
    pub fn open_default() -> anyhow::Result<Store> {
        let root = chosen_root()
            .context("could not work out the data folder; set PROJECT_TRANSFER_HOME")?;
        Store::open_at(root)
    }

    pub fn open_at(root: PathBuf) -> anyhow::Result<Store> {
        let store = Store {
            recovery: crate::recovery::History::new(&root),
            root,
        };
        for dir in [store.root.clone(), store.identity_dir(), store.logs_dir()] {
            std::fs::create_dir_all(&dir)
                .with_context(|| format!("could not create {}", dir.display()))?;
        }
        Ok(store)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Keeps the data home to its user where the system doesn't by
    /// itself. A home that can't be kept so is used as it is, as one on a
    /// disk without permissions is on any system.
    pub fn keep_private(&self) {
        #[cfg(windows)]
        if let Err(e) = crate::home_access::keep(&self.root) {
            let home = self.root.display();
            tracing::warn!("could not keep {home} to the account that uses it: {e}");
        }
    }

    pub fn load_or_create_instance(&self) -> anyhow::Result<InstanceSettings> {
        if let Some(existing) = self.read_json("instance.json")? {
            return Ok(existing);
        }
        let home = directories::UserDirs::new()
            .map(|d| d.home_dir().to_path_buf())
            .context("could not find the home folder")?;
        let settings = InstanceSettings {
            id: uuid::Uuid::new_v4(),
            name: crate::naming::default_name(&mut rand::rng()),
            projects_folder: home.join("Dev"),
            conditional_ignores: Vec::new(),
            project_ignores: Default::default(),
            recovery: Default::default(),
            extra_ignores: Vec::new(),
            always_include: Vec::new(),
            removed_default_ignores: Vec::new(),
            last_peer: None,
            theme: ThemeChoice::Dark,
            port: 0,
            last_started: None,
            project_sort: ProjectSort::Manual,
            project_order: Vec::new(),
            project_groups: Default::default(),
            command_order: Default::default(),
            command_view: Default::default(),
            watch: Default::default(),
            list_width: Default::default(),
            text_size: Default::default(),
            unwrapped: false,
            control_api: Default::default(),
            control_transfers: Default::default(),
            remote_timeout: Default::default(),
            proposals: Default::default(),
            proposal_preferences: String::new(),
            sounds: Default::default(),
            away_sounds: Default::default(),
            notifications: Default::default(),
            block_scratchpad: false,
            hide_tours: false,
            input_types: Vec::new(),
        };
        self.save_instance(&settings)?;
        Ok(settings)
    }

    pub fn save_instance(&self, s: &InstanceSettings) -> anyhow::Result<()> {
        self.write_json("instance.json", s)
    }

    /// Each peer's name made plain, as one kept from before is not.
    pub fn load_peers(&self) -> anyhow::Result<Vec<Peer>> {
        let peers: Vec<Peer> = self.read_json("peers.json")?.unwrap_or_default();
        let plain = |p: Peer| Peer {
            name: crate::plain::computer(&p.name, p.id),
            ..p
        };
        Ok(peers.into_iter().map(plain).collect())
    }

    pub fn save_peers(&self, p: &[Peer]) -> anyhow::Result<()> {
        self.write_json("peers.json", p)
    }

    pub fn load_projects(&self) -> anyhow::Result<Vec<Project>> {
        Ok(self.read_json("projects.json")?.unwrap_or_default())
    }

    pub fn save_projects(&self, p: &[Project]) -> anyhow::Result<()> {
        self.write_json("projects.json", p)
    }

    pub fn load_shared_commands(&self) -> anyhow::Result<Vec<SharedCommand>> {
        Ok(self.read_json("shared-commands.json")?.unwrap_or_default())
    }

    pub fn save_shared_commands(&self, c: &[SharedCommand]) -> anyhow::Result<()> {
        self.write_json("shared-commands.json", c)
    }

    pub fn load_secrets(&self) -> anyhow::Result<Vec<Secret>> {
        Ok(self.read_json("shared-secrets.json")?.unwrap_or_default())
    }

    /// Readable by its user only from the moment it is there.
    pub fn save_secrets(&self, all: &[Secret]) -> anyhow::Result<()> {
        let path = self.root.join("shared-secrets.json");
        let bytes = serde_json::to_vec_pretty(all)?;
        write_atomic_private(&path, &bytes)
            .with_context(|| format!("could not write {}", path.display()))
    }

    pub fn identity_dir(&self) -> PathBuf {
        self.root.join("identity")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    /// What both computers held after the last transfer of `project` that
    /// this computer started, unless another transfer has replaced it.
    pub fn load_baselines(&self, project: ProjectId) -> anyhow::Result<Option<Baselines>> {
        self.read_json(baselines_name(project))
    }

    pub fn save_baselines(&self, project: ProjectId, b: &Baselines) -> anyhow::Result<()> {
        let path = self.root.join(baselines_name(project));
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("could not create {}", dir.display()))?;
        }
        // Not pretty: it holds a number for every file in the project.
        let bytes = serde_json::to_vec(b)?;
        write_atomic(&path, &bytes).with_context(|| format!("could not write {}", path.display()))
    }

    /// For a project that is gone or has a new id: nothing would read it.
    pub fn remove_baselines(&self, project: ProjectId) -> anyhow::Result<()> {
        let path = self.root.join(baselines_name(project));
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(e).with_context(|| format!("could not remove {}", path.display()))
            }
            _ => Ok(()),
        }
    }

    /// A missing file is None; an unreadable or corrupt one is an error so the
    /// caller never overwrites the user's data with an empty list.
    fn read_json<T: DeserializeOwned>(&self, name: impl AsRef<Path>) -> anyhow::Result<Option<T>> {
        let path = self.root.join(name);
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).with_context(|| format!("could not read {}", path.display())),
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .with_context(|| format!("{} is not valid; fix or delete it", path.display()))
    }

    fn write_json<T: Serialize + ?Sized>(&self, name: &str, value: &T) -> anyhow::Result<()> {
        let path = self.root.join(name);
        let bytes = serde_json::to_vec_pretty(value)?;
        write_atomic(&path, &bytes).with_context(|| format!("could not write {}", path.display()))
    }
}

fn baselines_name(project: ProjectId) -> PathBuf {
    Path::new("baselines").join(format!("{project}.json"))
}

/// Writes to a temp file in the same directory, syncs it, then renames over the
/// target so a crash never leaves a half-written file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_atomic_with(path, bytes, false)
}

/// Like `write_atomic`, but the file is owner-only (0600 on unix) from the
/// moment it is created, so it is never visible with wider permissions.
pub fn write_atomic_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_atomic_with(path, bytes, true)
}

fn write_atomic_with(path: &Path, bytes: &[u8], private: bool) -> std::io::Result<()> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", uuid::Uuid::new_v4().simple()));
    let result = (|| {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        #[cfg(not(unix))]
        let _ = private;
        let mut f = opts.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
