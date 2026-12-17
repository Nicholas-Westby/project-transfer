//! Complete a scan with conditions found only on the other computer.
//! This runs before comparison and hashing, without visiting disk again.

use super::{Kind, Manifest};
use crate::ignore_rules::{Active, Matcher, is_clutter};
use std::collections::HashSet;

impl Manifest {
    pub(crate) fn apply_conditions(&mut self, matcher: &Matcher, active: &Active) {
        if active.is_empty() {
            return;
        }
        let mut pruned = HashSet::new();
        // Entries are sorted, so every folder precedes its descendants.
        self.entries.retain(|e| {
            if inside(&e.rel, &pruned) {
                return false;
            }
            let dir = e.kind == Kind::Dir;
            if !matcher.conditional_match(&e.rel, dir, active) {
                return true;
            }
            if dir {
                pruned.insert(e.rel.clone());
            } else {
                let name = e.rel.rsplit('/').next().unwrap_or(&e.rel);
                for parent in parents(&e.rel).chain([""]) {
                    *self.ignored_in_dir.entry(parent.to_string()).or_default() += 1;
                    if is_clutter(name) {
                        *self.clutter_in_dir.entry(parent.to_string()).or_default() += 1;
                    }
                }
            }
            false
        });
        if !pruned.is_empty() {
            self.ignored_dirs.retain(|d| !inside(d, &pruned));
            self.not_utf8.retain(|d| !inside(d, &pruned));
            // As with a folder pruned at scan time, its files count
            // only when a transfer will remove the parent.
            for dir in &pruned {
                for counts in [&mut self.ignored_in_dir, &mut self.clutter_in_dir] {
                    if let Some(n) = counts.remove(dir) {
                        for parent in parents(dir).chain([""]) {
                            if let Some(count) = counts.get_mut(parent) {
                                *count = count.saturating_sub(n);
                            }
                        }
                    }
                }
            }
            self.ignored_dirs.extend(pruned);
            self.ignored_dirs.sort();
        }
    }
}

fn parents(rel: &str) -> impl Iterator<Item = &str> {
    rel.match_indices('/').map(|(i, _)| &rel[..i])
}

fn inside(rel: &str, dirs: &HashSet<String>) -> bool {
    !dirs.is_empty() && parents(rel).any(|p| dirs.contains(p))
}
