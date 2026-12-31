//! Gitignore-style rules deciding which paths take part in a transfer.

mod conditions;
pub mod explain;
#[cfg(test)]
mod explain_tests;
pub(crate) mod suggest;
use crate::model::{InstanceSettings, ProjectId};
use anyhow::Context;
pub(crate) use conditions::Active;
pub use conditions::{CONDITIONAL_DEFAULTS, Conditional};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;
use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfc_quick};

pub const DEFAULT_IGNORES: &[&str] = &[
    "node_modules/",
    "bin/",
    "obj/",
    "packages/",
    "dist/",
    ".build/",
    "target/",
    ".DS_Store",
    "Thumbs.db",
    // What Office, LibreOffice, Vim and Emacs keep beside a file that is
    // open, or write as they save it.
    "~$*",
    "~*.tmp",
    ".~lock.*#",
    ".*.swp",
    ".#*",
    ".vs/",
    ".idea/",
    "__pycache__/",
    ".pytest_cache/",
    ".gradle/",
    ".next/",
    ".nuxt/",
    ".cache/",
    "*.pt-tmp",
];

/// Suffix of the half-written files a transfer leaves behind; never sent.
pub(crate) const TEMP_SUFFIX: &str = ".pt-tmp";

/// Whether a file of this name is one the system or this app drops in a
/// folder by itself: Finder's, Explorer's, a transfer's half-written
/// file. Nobody made it, so a folder that goes takes nobody's work with
/// it. It only says so of a file the ignore list leaves out.
pub(crate) fn is_clutter(name: &str) -> bool {
    matches!(name, ".DS_Store" | "Thumbs.db") || name.ends_with(TEMP_SUFFIX)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct ProjectIgnores {
    #[serde(default)]
    pub patterns: Vec<String>,
    #[serde(default)]
    pub conditional: Vec<Conditional>,
}

impl ProjectIgnores {
    pub fn len(&self) -> usize {
        self.patterns.len() + self.conditional.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct IgnoreSpec {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditional: Vec<Conditional>,
    pub patterns: Vec<String>,
    pub always_include: Vec<String>,
    pub send_everything: bool,
    /// A rule holds for a name that reads like it, whether the disk has an
    /// accent as a part of its letter or as a sign after it, as names from
    /// a Mac can. Not so in a version that doesn't say this: both copies of
    /// a transfer are then read letter by letter, or what one computer alone
    /// leaves out would look deleted there.
    #[serde(default)]
    pub by_look: bool,
}

impl IgnoreSpec {
    pub fn for_project(s: &InstanceSettings, id: ProjectId) -> Self {
        let mut spec = Self::from_settings(s);
        if let Some(list) = s.project_ignores.get(&id) {
            spec.patterns.extend_from_slice(&list.patterns);
            spec.conditional.extend_from_slice(&list.conditional);
        }
        spec
    }

    pub fn from_settings(s: &InstanceSettings) -> IgnoreSpec {
        let mut patterns: Vec<String> = DEFAULT_IGNORES
            .iter()
            .filter(|d| !s.removed_default_ignores.iter().any(|r| r == **d))
            .map(|d| d.to_string())
            .collect();
        patterns.extend(s.extra_ignores.iter().cloned());
        IgnoreSpec {
            patterns,
            conditional: s.conditional_ignores.clone(),
            always_include: s.always_include.clone(),
            send_everything: false,
            by_look: true,
        }
    }

    /// The same with each rule in both spellings of its accents, for a
    /// computer that reads them letter by letter (`by_look`). The two may
    /// store one folder's name in other ways, and what one alone left out
    /// would look deleted there. Not so for conditional rules, which both
    /// computers know by their places in the list.
    pub fn spelled_out(mut self) -> IgnoreSpec {
        for rules in [&mut self.patterns, &mut self.always_include] {
            // A later rule goes before an earlier one, so each stays with
            // its own.
            *rules = rules.iter().flat_map(|rule| spellings(rule)).collect();
        }
        self
    }
}

/// `rule` as it is, and then in what other spellings of it there are.
fn spellings(rule: &str) -> Vec<String> {
    let mut all = vec![rule.to_string()];
    // In one of several characters, an accent of its own would be one more.
    if !rule.is_ascii() && !rule.contains('[') {
        for other in [rule.nfc().collect(), rule.nfd().collect()] {
            if !all.contains(&other) {
                all.push(other);
            }
        }
    }
    all
}

#[derive(Clone)]
pub struct Matcher {
    conditions: Option<Arc<conditions::Conditions>>,
    active: Active,
    ignored: Gitignore,
    included: Gitignore,
    send_everything: bool,
    /// See `IgnoreSpec::by_look`.
    pub(crate) by_look: bool,
}

/// `s` with each accent as a part of its letter, where `by_look` says so.
fn read(s: &str, by_look: bool) -> Cow<'_, str> {
    match !by_look || s.is_ascii() || is_nfc_quick(s.chars()) == IsNormalized::Yes {
        true => s.into(),
        false => s.nfc().collect::<String>().into(),
    }
}

/// A literal file or folder name as a pattern: characters that patterns
/// give a meaning to match only themselves.
pub fn escape(name: &str) -> String {
    let last = name.chars().count().saturating_sub(1);
    let mut out = String::with_capacity(name.len());
    for (i, c) in name.chars().enumerate() {
        // A pattern loses the spaces around it unless they are escaped.
        let edge = (i == 0 || i == last) && c == ' ';
        let special = matches!(c, '*' | '?' | '[' | ']' | '{' | '}' | '\\')
            || (i == 0 && matches!(c, '!' | '#'));
        if special || edge {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `pattern` without the spaces around it. A trailing space that a backslash
/// escapes is part of a name, so it stays.
pub fn trim(pattern: &str) -> &str {
    let start = pattern.trim_start();
    let end = start.trim_end();
    let slashes = end.bytes().rev().take_while(|b| *b == b'\\').count();
    if slashes % 2 == 1 && start[end.len()..].starts_with(' ') {
        &start[..end.len() + 1]
    } else {
        end
    }
}

/// Whether two patterns read the same, and so do the same (`read`).
pub fn alike(a: &str, b: &str) -> bool {
    read(a, true) == read(b, true)
}

/// Why `pattern` can't be used, in the parser's words.
pub fn check(pattern: &str) -> Result<(), String> {
    match GitignoreBuilder::new("").add_line(None, pattern) {
        Ok(_) => Ok(()),
        Err(ignore::Error::Glob { err, .. }) => Err(err),
        Err(e) => Err(e.to_string()),
    }
}

fn build(lines: &[String], by_look: bool) -> anyhow::Result<Gitignore> {
    let mut b = GitignoreBuilder::new("");
    for line in lines {
        b.add_line(None, &read(line, by_look))
            .with_context(|| format!("invalid ignore pattern \"{line}\""))?;
    }
    Ok(b.build()?)
}

impl Matcher {
    pub fn new(spec: &IgnoreSpec) -> anyhow::Result<Matcher> {
        let by_look = spec.by_look;
        Ok(Matcher {
            conditions: conditions::Conditions::compile(&spec.conditional, by_look)?,
            active: Active::default(),
            ignored: build(&spec.patterns, by_look)?,
            included: build(&spec.always_include, by_look)?,
            send_everything: spec.send_everything,
            by_look,
        })
    }

    fn read<'a>(&self, s: &'a str) -> Cow<'a, str> {
        read(s, self.by_look)
    }

    /// `rel` uses '/' separators and has no leading slash.
    pub fn is_ignored(&self, rel: &str, is_dir: bool) -> bool {
        if rel.ends_with(TEMP_SUFFIX) {
            return true;
        }
        if self.send_everything {
            return false;
        }
        let read = &*self.read(rel);
        if self
            .included
            .matched_path_or_any_parents(read, is_dir)
            .is_ignore()
        {
            return false;
        }
        self.ignored
            .matched_path_or_any_parents(read, is_dir)
            .is_ignore()
            || self.conditional_match(rel, is_dir, &self.active)
    }

    /// Whether a scan leaves `rel` out. A scan never looks inside a folder
    /// it leaves out, so nothing under one comes back, not even a path that
    /// always include names.
    pub fn leaves_out(&self, rel: &str, is_dir: bool) -> bool {
        self.leaves_out_with(rel, is_dir, &mut HashMap::new())
    }

    /// `leaves_out` for many paths; `seen` keeps each folder's answer.
    pub fn leaves_out_with(
        &self,
        rel: &str,
        is_dir: bool,
        seen: &mut HashMap<String, bool>,
    ) -> bool {
        let above = match rel.rfind('/') {
            Some(i) => self.folder_left_out(&rel[..i], seen),
            None => false,
        };
        above || self.is_ignored(rel, is_dir)
    }

    fn folder_left_out(&self, dir: &str, seen: &mut HashMap<String, bool>) -> bool {
        if let Some(out) = seen.get(dir) {
            return *out;
        }
        let out = self.leaves_out_with(dir, true, seen);
        seen.insert(dir.to_string(), out);
        out
    }
}

#[cfg(test)]
#[path = "ignore_rules_tests.rs"]
mod tests;
