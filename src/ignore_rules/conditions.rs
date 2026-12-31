//! A condition names a file in the target's own directory. Its glob
//! sees only a name from the listing, never a path to open.

use super::{Matcher, TEMP_SUFFIX, alike, build, check, read, trim};
use anyhow::Context;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use ignore::gitignore::Gitignore;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Opt-in so an update leaves existing transfers alone, including on a
/// computer whose user turned off the unconditional version.
pub const CONDITIONAL_DEFAULTS: &[(&str, &str)] = &[
    ("bin/", "*.csproj"),
    ("obj/", "*.csproj"),
    ("target/", "Cargo.toml"),
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conditional {
    pub pattern: String,
    pub alongside: String,
}

impl Conditional {
    pub fn new(pattern: &str, alongside: &str) -> Self {
        Self {
            pattern: trim(pattern).to_owned(),
            alongside: trim(alongside).to_owned(),
        }
    }

    /// See `super::alike`.
    pub fn alike(&self, other: &Self) -> bool {
        alike(&self.pattern, &other.pattern) && alike(&self.alongside, &other.alongside)
    }

    pub fn built_in(&self) -> bool {
        CONDITIONAL_DEFAULTS.contains(&(self.pattern.as_str(), self.alongside.as_str()))
    }

    /// Keep the normal list's comments and exceptions out of a rule
    /// that can only mean "ignore this".
    pub fn check(&self) -> Result<(), String> {
        self.checked_marker(true).map(drop)
    }

    fn checked_marker(&self, by_look: bool) -> Result<globset::Glob, String> {
        let target = self.pattern.as_str();
        if target.trim_matches('/').is_empty() || target.starts_with(['!', '#']) {
            return Err("Enter a file or folder pattern to ignore.".into());
        }
        check(target).map_err(|e| format!("This pattern can't be used: {e}."))?;
        let name = self.alongside.as_str();
        if matches!(name, "" | "." | "..") || name.contains('/') || name.starts_with(['!', '#']) {
            return Err("Use a file name or pattern like *.csproj without a folder path.".into());
        }
        GlobBuilder::new(&read(name, by_look))
            .backslash_escape(true)
            .literal_separator(true)
            .build()
            .map_err(|e| format!("Check the file name pattern. {}.", e.kind()))
    }
}

/// Relative parent directory ("" at the root) to applicable rule indices.
pub type Active = BTreeMap<String, Vec<usize>>;

pub(super) struct Conditions {
    markers: GlobSet,
    last_byte: [bool; 256],
    targets: Vec<Gitignore>,
    any: Gitignore,
    dirs_only: bool,
}

impl Conditions {
    pub(super) fn compile(
        rules: &[Conditional],
        by_look: bool,
    ) -> anyhow::Result<Option<Arc<Self>>> {
        if rules.is_empty() {
            return Ok(None);
        }
        let mut markers = GlobSetBuilder::new();
        let mut last_byte = [false; 256];
        let mut targets = Vec::new();
        let mut patterns = Vec::new();
        for rule in rules {
            let marker = rule
                .checked_marker(by_look)
                .map_err(anyhow::Error::msg)
                .with_context(|| {
                    format!(
                        "Invalid rule for `{}` alongside `{}`",
                        rule.pattern, rule.alongside
                    )
                })?;
            // Most names cannot end a marker glob. A literal last
            // letter rules them out before preparing a glob candidate
            // for every source file. A wildcard ending lets all through.
            match rule.alongside.as_bytes().last() {
                Some(b) if b.is_ascii_alphanumeric() => last_byte[*b as usize] = true,
                _ => last_byte.fill(true),
            }
            markers.add(marker);
            targets.push(build(std::slice::from_ref(&rule.pattern), by_look)?);
            patterns.push(rule.pattern.clone());
        }
        Ok(Some(Arc::new(Self {
            markers: markers.build()?,
            last_byte,
            targets,
            any: build(&patterns, by_look)?,
            dirs_only: patterns.iter().all(|p| p.ends_with('/')),
        })))
    }
}

impl Matcher {
    pub(crate) fn has_conditions(&self) -> bool {
        self.conditions.is_some()
    }

    /// Whether a rule goes by files of this name beside its target.
    pub(crate) fn is_marker(&self, name: &str) -> bool {
        let conditions = self.conditions.as_ref();
        !self.send_everything && conditions.is_some_and(|c| c.markers.is_match(&*self.read(name)))
    }

    pub(crate) fn observe(
        &self,
        name: &str,
        rel: &str,
        active: &mut Active,
        markers: &mut super::explain::Markers,
        hits: &mut Vec<usize>,
    ) {
        if let Some(c) = &self.conditions
            && name
                .as_bytes()
                .last()
                .is_some_and(|b| c.last_byte[*b as usize])
            && !name.ends_with(TEMP_SUFFIX)
        {
            c.markers.matches_into(&*self.read(name), hits);
            if !hits.is_empty() {
                let names = markers.entry(rel.to_owned()).or_default();
                for &i in hits.iter() {
                    names.entry(i).or_insert_with(|| name.to_owned());
                }
                let rules = active.entry(rel.to_owned()).or_default();
                rules.extend_from_slice(hits);
                rules.sort_unstable();
                rules.dedup();
            }
        }
    }

    /// Only possible targets need to wait for the rest of the listing.
    pub(crate) fn waits_for_siblings(&self, rel: &str, is_dir: bool) -> bool {
        !self.send_everything
            && self.conditions.as_ref().is_some_and(|c| {
                (is_dir || !c.dirs_only) && c.any.matched(&*self.read(rel), is_dir).is_ignore()
            })
    }

    pub(crate) fn conditional_match(&self, rel: &str, is_dir: bool, active: &Active) -> bool {
        self.condition_rule(rel, is_dir, active).is_some()
            && !self
                .included
                .matched_path_or_any_parents(&*self.read(rel), is_dir)
                .is_ignore()
    }

    pub(super) fn condition_rule(&self, rel: &str, is_dir: bool, active: &Active) -> Option<usize> {
        if active.is_empty()
            || self.send_everything
            || (!is_dir && self.conditions.as_ref().is_some_and(|c| c.dirs_only))
        {
            return None;
        }
        let parent = rel.rsplit_once('/').map_or("", |(dir, _)| dir);
        let (Some(indices), Some(c)) = (active.get(parent), &self.conditions) else {
            return None;
        };
        // Test only this entry. A match on a parent would put the
        // condition one or more levels away from its target.
        let rel = &*self.read(rel);
        indices.iter().copied().find(|i| {
            c.targets
                .get(*i)
                .is_some_and(|t| t.matched(rel, is_dir).is_ignore())
        })
    }

    /// A marker may be new on one computer. Both scans must agree about
    /// what to omit or a missing entry would look like a deletion.
    pub(crate) fn for_pair(
        &self,
        a: &mut crate::manifest::Manifest,
        b: &mut crate::manifest::Manifest,
    ) -> Self {
        let mut paired = self.clone();
        if !self.has_conditions() {
            return paired;
        }
        for found in [&a.conditions, &b.conditions].into_iter().flatten() {
            for (dir, rules) in found {
                let union = paired.active.entry(dir.clone()).or_default();
                union.extend_from_slice(rules);
                union.sort_unstable();
                union.dedup();
            }
        }
        if !self.send_everything {
            for m in [a, b] {
                if m.conditions.as_ref() != Some(&paired.active) {
                    m.apply_conditions(&paired, &paired.active);
                    // The preview of a sync reuses these scans.
                    m.conditions = Some(paired.active.clone());
                }
            }
        }
        paired
    }

    pub(crate) fn usual(&self) -> Option<Self> {
        self.send_everything.then(|| Self {
            send_everything: false,
            ..self.clone()
        })
    }
}
