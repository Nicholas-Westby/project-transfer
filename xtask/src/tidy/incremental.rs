//! Cargo leaves incremental builds of renamed tests. Other packages,
//! including local dependencies, can have their own builds beside them.

use super::{PACKAGE, folders_in, older_cargo};
use anyhow::{Context, Result};
use std::collections::HashSet;
use std::path::Path;

pub(super) fn clear(folder: &Path) -> Result<()> {
    let incremental = folder.join("incremental");
    if incremental.is_symlink() || !incremental.is_dir() {
        return Ok(());
    }
    let older = folders_in(&folder.join(".fingerprint"))
        .into_iter()
        .filter(|dir| older_cargo::our_hash(dir).is_some());
    let newer = folders_in(&folder.join("build").join(PACKAGE))
        .into_iter()
        .map(|dir| dir.join("fingerprint"));
    let mut tests = HashSet::new();
    for fingerprint in older.chain(newer) {
        for entry in std::fs::read_dir(fingerprint)
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name();
            let Some(name) = name
                .to_str()
                .and_then(|s| s.strip_prefix("test-integration-test-"))
            else {
                continue;
            };
            let name = name.strip_suffix(".json").unwrap_or(name);
            tests.insert(name.replace('-', "_"));
        }
    }
    for path in folders_in(&incremental) {
        let name = path.file_name().and_then(|s| s.to_str());
        let Some((name, hash)) = name.and_then(|s| s.rsplit_once('-')) else {
            continue;
        };
        if tests.contains(name)
            && !hash.is_empty()
            && hash.bytes().all(|c| c.is_ascii_alphanumeric())
        {
            std::fs::remove_dir_all(&path)
                .with_context(|| format!("could not clear {}", path.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_test_names_from_this_package_are_cleared() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        for (record, name) in [
            (".fingerprint/project-transfer-00000000000000a1", "older"),
            ("build/project-transfer/123/fingerprint", "newer"),
            (".fingerprint/other-00000000000000a2", "other"),
        ] {
            let record = folder.join(record);
            std::fs::create_dir_all(&record).unwrap();
            std::fs::write(record.join(format!("test-integration-test-{name}")), "").unwrap();
        }
        let cache = folder.join("incremental");
        for name in [
            "older-ab12",
            "newer-001",
            "other-123",
            "older_test-abc",
            "xtask-abc",
        ] {
            std::fs::create_dir_all(cache.join(name)).unwrap();
        }
        clear(folder).unwrap();
        assert_eq!(
            folders_in(&cache),
            ["older_test-abc", "other-123", "xtask-abc"].map(|n| cache.join(n))
        );
    }
}
