//! Builds by cargo before 1.100, which keeps those of every package together
//! in deps/. Its `clean` knows this project's by the names its targets have
//! now, so it leaves the programs of tests since renamed. A newer cargo has a
//! folder for each package, and its `clean` leaves every older build alone.

use super::PACKAGE;
use anyhow::{Context, Result};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Clears this project's builds of that kind out of `folder`, such as
/// target/debug. Cargo keeps a record of each build, in a folder named after
/// the package and a hash, and the files of the build bear the same hash.
pub fn clear(folder: &Path) -> Result<()> {
    let records = entries(&folder.join(".fingerprint"));
    let ours: HashSet<String> = records.iter().filter_map(|r| our_hash(r)).collect();
    for dir in ["deps", "build"] {
        for path in entries(&folder.join(dir)) {
            if hash(&path).is_some_and(|h| ours.contains(&h)) {
                remove(&path)?;
            }
        }
    }
    // Last, so that one cut short can be run again.
    records
        .iter()
        .filter(|r| our_hash(r).is_some())
        .try_for_each(|r| remove(r))
}

pub(super) fn entries(dir: &Path) -> Vec<PathBuf> {
    let found = std::fs::read_dir(dir).into_iter().flatten().flatten();
    found.map(|e| e.path()).collect()
}

/// The hash that the record of one of the app's builds is named after.
pub(super) fn our_hash(record: &Path) -> Option<String> {
    record_hash(record, PACKAGE)
}

/// The hash that the record of a build of `package` is named after.
pub(super) fn record_hash(record: &Path, package: &str) -> Option<String> {
    let name = record.file_name()?.to_str()?;
    let hash = name.strip_prefix(package)?.strip_prefix('-')?;
    // Not that of a package whose name only starts the same.
    let is_hash = hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit());
    is_hash.then(|| hash.to_string())
}

/// The last part of a name such as `some_test-0123456789abcdef.exe`.
fn hash(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let (_, hash) = name.split('.').next()?.rsplit_once('-')?;
    Some(hash.to_string())
}

pub(super) fn remove(path: &Path) -> Result<()> {
    match path.is_dir() {
        true => std::fs::remove_dir_all(path),
        false => std::fs::remove_file(path),
    }
    .with_context(|| format!("could not clear {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As cargo 1.99 leaves them, so that this is tested with any cargo.
    #[test]
    fn only_this_projects_builds_are_cleared() {
        let target = tempfile::tempdir().unwrap();
        let folder = target.path();
        let make = |names: &[&str]| {
            for name in names {
                let path = folder.join(name);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, "").unwrap();
            }
        };
        make(&[
            ".fingerprint/project-transfer-00000000000000a1/lib-project_transfer",
            ".fingerprint/project-transfer-00000000000000a2/test-integration-test-old_name",
            ".fingerprint/project-transfer-00000000000000a3/run-build-script-build-script-build",
            "build/project-transfer-00000000000000a3/output",
            "deps/libproject_transfer-00000000000000a1.rlib",
            "deps/old_name-00000000000000a2",
            "deps/old_name-00000000000000a2.0abc.1def.rcgu.o",
            "deps/old_name-00000000000000a2.d",
            "deps/old_name-00000000000000a2.exe",
        ]);
        let others = [
            ".fingerprint/project-transfer-kit-00000000000000b1/lib-project_transfer_kit",
            ".fingerprint/some-dependency-00000000000000b2/lib-some_dependency",
            ".fingerprint/xtask-00000000000000b3/bin-xtask",
            "build/some-dependency-00000000000000b4/output",
            "deps/libproject_transfer_kit-00000000000000b1.rlib",
            "deps/libsome_dependency-00000000000000b2.rlib",
            "deps/xtask-00000000000000b3.exe",
        ];
        make(&others);

        clear(folder).unwrap();
        let mut left: Vec<String> = [".fingerprint", "build", "deps"]
            .iter()
            .flat_map(|dir| entries(&folder.join(dir)))
            .flat_map(|path| {
                if path.is_dir() {
                    entries(&path)
                } else {
                    vec![path]
                }
            })
            .map(|path| path.strip_prefix(folder).unwrap().to_owned())
            .map(|path| path.to_str().unwrap().replace('\\', "/"))
            .collect();
        left.sort();
        assert_eq!(left, others);
        // Nor does a folder without any such build stop it.
        clear(&folder.join("none")).unwrap();
    }
}
