//! What cargo before 1.100 records of each build, in a folder of
//! .fingerprint named after the package and a hash that the build's files in
//! deps/ bear too. Measured with cargo 1.99, as none of this is documented.

use super::folders_in;
use super::older_cargo::{entries, record_hash};
use serde_json::Value;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub(super) struct Build {
    pub record: PathBuf,
    /// What its files in deps/ are called, before any `.` and after any `lib`.
    pub stem: String,
    /// What is built and how: the builds that can replace each other have
    /// the same here.
    pub kind: Vec<String>,
    pub crate_name: String,
    /// The crates it needs: their names in the code, and IDs that differ from
    /// one version of a package to the next.
    pub needs: BTreeSet<(String, u64)>,
    /// Cargo's fingerprint of this build, and of the builds it was made from.
    pub fingerprint: Option<u64>,
    pub made_from: Vec<u64>,
    /// The project's version it was made for, where its code reads that.
    pub version: Option<String>,
    pub started: SystemTime,
    pub ended: SystemTime,
}

#[derive(Default)]
pub(super) struct Records {
    pub builds: Vec<Build>,
    /// The crates of records that can't be read, which are left alone.
    pub unread: HashSet<String>,
}

/// The builds of `packages` in `folder`, such as target/debug.
pub(super) fn read(folder: &Path, packages: &[String]) -> Records {
    let mut found = Records::default();
    for record in folders_in(&folder.join(".fingerprint")) {
        let hash = |package: &str| record_hash(&record, package);
        let ours = packages.iter().find_map(|p| Some((p, hash(p)?)));
        let Some((package, hash)) = ours else {
            continue;
        };
        let kinds = kinds(&record);
        let build = match &kinds[..] {
            [kind] => build(folder, &record, package, &hash, kind),
            _ => None,
        };
        match build {
            Some(build) => found.builds.push(build),
            None => found
                .unread
                .extend(kinds.iter().filter_map(|k| crate_of(k))),
        }
    }
    found
}

fn kinds(record: &Path) -> Vec<String> {
    let kind = |path: PathBuf| {
        Some(
            path.file_name()?
                .to_str()?
                .strip_suffix(".json")?
                .to_string(),
        )
    };
    entries(record).into_iter().filter_map(kind).collect()
}

fn build(folder: &Path, record: &Path, package: &str, hash: &str, kind: &str) -> Option<Build> {
    let crate_name = crate_of(kind)?;
    let text = std::fs::read(record.join(format!("{kind}.json"))).ok()?;
    let json: Value = serde_json::from_slice(&text).ok()?;
    let mut same = vec![package.to_string(), kind.to_string()];
    for part in [
        "target",
        "profile",
        "path",
        "features",
        "rustflags",
        "config",
        "compile_kind",
    ] {
        same.push(json.get(part)?.to_string());
    }
    let deps = json["deps"].as_array()?;
    let need = |dep: &Value| Some((dep.get(1)?.as_str()?.to_string(), dep.get(0)?.as_u64()?));
    let written = |name: &str| record.join(name).metadata().ok()?.modified().ok();
    let stem = format!("{crate_name}-{hash}");
    Some(Build {
        record: record.to_path_buf(),
        kind: same,
        needs: deps.iter().map(need).collect::<Option<_>>()?,
        fingerprint: fingerprint(&record.join(kind)),
        made_from: deps.iter().filter_map(|d| d.get(3)?.as_u64()).collect(),
        version: version(&folder.join("deps").join(format!("{stem}.d"))),
        started: written("invoked.timestamp")?,
        ended: written(kind)?,
        crate_name,
        stem,
    })
}

/// The crate that a record's `kind` names, such as
/// `test-integration-test-peer-names`. None for a build script, whose record
/// is tiny, and for what this project doesn't have, such as examples.
pub(super) fn crate_of(kind: &str) -> Option<String> {
    let target = kind.strip_prefix("test-").unwrap_or(kind);
    ["lib-", "bin-", "integration-test-", "bench-"]
        .iter()
        .find_map(|kind| target.strip_prefix(kind))
        .map(|name| name.replace('-', "_"))
}

/// Cargo writes a build's fingerprint as the hex digits of its bytes, lowest
/// first, and as a plain number in the records of the builds made from it.
fn fingerprint(file: &Path) -> Option<u64> {
    let digits = std::fs::read_to_string(file).ok()?;
    let number = u64::from_str_radix(&digits, 16).ok()?;
    (digits.len() == 16).then(|| number.swap_bytes())
}

/// Cargo adds the variables that the code reads to the list of files a build
/// was made from.
fn version(files: &Path) -> Option<String> {
    let text = std::fs::read(files).ok()?;
    String::from_utf8_lossy(&text)
        .lines()
        .find_map(|line| line.strip_prefix("# env-dep:CARGO_PKG_VERSION="))
        .map(|version| version.trim().to_string())
}
