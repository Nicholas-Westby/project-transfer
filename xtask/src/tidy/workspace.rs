//! What this project's manifests declare today, to tell the builds that are
//! still of use from those that aren't.

use super::{folders_in, older_cargo};
use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;

pub(super) struct Workspace {
    pub packages: Vec<String>,
    /// The crates its code can name, as cargo's records spell them.
    crates: HashSet<String>,
    /// The packages it depends on by their own names.
    dependencies: Vec<String>,
}

impl Workspace {
    pub fn read(root: &Path) -> Result<Self> {
        crate::metadata(root)
            .and_then(|m| Self::from_metadata(&m).context("cargo metadata lists no packages"))
            .context("could not read this project's manifests, so nothing was cleared")
    }

    /// None when anything is missing: with a dependency left out, builds in
    /// use would look replaced.
    pub fn from_metadata(metadata: &Value) -> Option<Self> {
        let name = |v: &Value| Some(v["name"].as_str()?.to_string());
        let (mut packages, mut crates, mut dependencies) = (vec![], HashSet::new(), vec![]);
        for package in metadata["packages"].as_array()? {
            packages.push(name(package)?);
            crates.insert(name(package)?);
            for target in package["targets"].as_array()? {
                crates.insert(name(target)?);
            }
            for dependency in package["dependencies"].as_array()? {
                if let Some(renamed) = dependency["rename"].as_str() {
                    crates.insert(renamed.to_string());
                } else {
                    crates.insert(name(dependency)?);
                    dependencies.push(name(dependency)?);
                }
            }
        }
        let crates = crates.iter().map(|c| c.replace('-', "_")).collect();
        (!packages.is_empty()).then_some(Self {
            packages,
            crates,
            dependencies,
        })
    }

    /// The crates that a build in `folder` can need and still be of use. The
    /// manifests give a dependency's package, and its library can have
    /// another name, as `md-5` is `md5`: the package's own record says so.
    pub fn crates(&self, folder: &Path) -> HashSet<String> {
        let mut crates = self.crates.clone();
        for record in folders_in(&folder.join(".fingerprint")) {
            let is = |d: &String| older_cargo::record_hash(&record, d).is_some();
            if self.dependencies.iter().any(is) {
                crates.extend(older_cargo::entries(&record).iter().filter_map(|file| {
                    let name = file.file_name()?.to_str()?.strip_prefix("lib-")?;
                    (!name.ends_with(".json")).then(|| name.replace('-', "_"))
                }));
            }
        }
        crates
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_that_leaves_something_out_is_not_used() {
        let package = |dependency: &str| {
            let text = format!(
                r#"{{"packages": [{{"name": "xtask", "targets": [], "dependencies": [{dependency}]}}]}}"#
            );
            Workspace::from_metadata(&serde_json::from_str(&text).unwrap())
        };
        let read = package(r#"{"name": "some-crate", "rename": null}"#).unwrap();
        assert!(read.crates.contains("some_crate") && read.crates.contains("xtask"));
        assert!(package(r#"{"rename": null}"#).is_none());
        for text in [
            "{}",
            r#"{"packages": []}"#,
            r#"{"packages": [{"name": "xtask"}]}"#,
        ] {
            assert!(Workspace::from_metadata(&serde_json::from_str(text).unwrap()).is_none());
        }
    }
}
