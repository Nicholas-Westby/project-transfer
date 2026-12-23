//! A target folder as cargo 1.99 leaves it, made by hand for the tests.

use super::replaced::{Cleared, clear};
use super::workspace::Workspace;
use super::{folders_in, older_cargo, records};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A dependency as a record names it: its package's ID, its name in the code
/// and how it was built itself.
pub type Dep = (u64, &'static str, u64);

pub const ANYHOW: Dep = (1, "anyhow", 10);
pub const IMAGE: Dep = (2, "image", 20);

/// Seconds after an hour nobody remembers, so that no test waits.
pub fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + seconds)
}

pub fn write(path: &Path, text: &str, written: SystemTime) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(written).unwrap();
}

pub struct Folder(pub tempfile::TempDir);

impl Folder {
    pub fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    /// A build as cargo 1.99 leaves it, compiled from 10 seconds before
    /// `ended` until then, with the files of a library and of a program.
    /// `name` is the package and the last two digits of the hash.
    pub fn build(&self, name: &str, kind: &str, deps: &[Dep], ended: u64) {
        let (package, digits) = name.rsplit_once('-').unwrap();
        let hash = format!("{digits:0>16}");
        let record = format!(".fingerprint/{package}-{hash}");
        let json = serde_json::json!({
            "target": 5, "profile": 6, "path": 7, "features": "[]", "rustflags": [],
            "config": 8, "compile_kind": 0, "rustc": 9,
            "deps": deps.iter().map(|(id, name, built)| (id, name, false, built)).collect::<Vec<_>>(),
        });
        let stamp = self.path(&format!("{record}/invoked.timestamp"));
        write(&stamp, "", at(ended - 10));
        write(
            &self.path(&format!("{record}/{kind}.json")),
            &json.to_string(),
            at(ended),
        );
        // Its fingerprint is the hash, as a number.
        let fingerprint = u64::from_str_radix(&hash, 16).unwrap().swap_bytes();
        let fingerprint = format!("{fingerprint:016x}");
        write(
            &self.path(&format!("{record}/{kind}")),
            &fingerprint,
            at(ended),
        );
        let name = records::crate_of(kind).unwrap();
        for file in [
            format!("lib{name}-{hash}.rlib"),
            format!("lib{name}-{hash}.rmeta"),
            format!("{name}-{hash}"),
            format!("{name}-{hash}.exe"),
            format!("{name}-{hash}.d"),
            format!("{name}-{hash}.0abc.1def.rcgu.o"),
        ] {
            write(&self.path("deps").join(file), "", at(ended));
        }
    }

    pub fn version(&self, stem: &str, version: &str) {
        let text = format!("lib.rs:\n\n# env-dep:CARGO_PKG_VERSION={version}\n");
        std::fs::write(self.path(&format!("deps/{stem}.d")), text).unwrap();
    }

    pub fn incremental(&self, name: &str, written: u64) {
        let file = format!("incremental/{name}/s-session/query-cache.bin");
        write(&self.path(&file), "", at(written));
    }

    pub fn clear(&self) -> Cleared {
        clear(self.0.path(), &workspace(), true, None).unwrap()
    }

    /// The hashes that something is left of, by their last two digits, each
    /// with how many files deps/ has for it.
    pub fn left(&self) -> Vec<(String, usize)> {
        let mut left = std::collections::BTreeMap::new();
        for record in folders_in(&self.path(".fingerprint")) {
            let name = record.to_str().unwrap();
            left.insert(name[name.len() - 2..].to_string(), 0);
        }
        for file in older_cargo::entries(&self.path("deps")) {
            let name = file.file_name().unwrap().to_str().unwrap().to_string();
            let stem = name.split('.').next().unwrap();
            *left.entry(stem[stem.len() - 2..].to_string()).or_default() += 1;
        }
        left.into_iter().collect()
    }

    pub fn left_incremental(&self) -> Vec<String> {
        folders_in(&self.path("incremental"))
            .iter()
            .map(|p| p.file_name().unwrap().to_str().unwrap().to_string())
            .collect()
    }
}

pub fn workspace() -> Workspace {
    Workspace::from_metadata(&serde_json::json!({"packages": [
        {"name": "project-transfer", "targets": [{"name": "project_transfer"}],
         "dependencies": [{"name": "anyhow", "rename": null}, {"name": "md-5", "rename": null}]},
        {"name": "xtask", "targets": [{"name": "xtask"}],
         "dependencies": [{"name": "picture", "rename": "image"}]},
    ]}))
    .unwrap()
}

pub fn builds(hashes: &[&str]) -> Vec<(String, usize)> {
    hashes.iter().map(|h| (h.to_string(), 6)).collect()
}
