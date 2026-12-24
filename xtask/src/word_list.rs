//! Keeps `words.txt` (every word in the repository's text files) and
//! `word-changes.txt` (the words added or removed since the last push, by
//! this commit or an earlier one) up to date, and likewise `phrases.txt`
//! and `phrase-changes.txt`. The pre-commit hook runs this so a reviewer can
//! spot odd terms before a push without reading the whole diff.

mod files;
mod tally;
mod unpushed;

use anyhow::{Context, Result};
use std::collections::HashSet;
use std::path::Path;
use unpushed::{Changes, Unpushed};

pub const WORDS: &str = "words.txt";
pub const WORD_CHANGES: &str = "word-changes.txt";
pub const PHRASES: &str = "phrases.txt";
pub const PHRASE_CHANGES: &str = "phrase-changes.txt";

/// Paths left out. Only files git tracks are read, so build output and
/// `.git` are out already; these are tracked but generated.
const EXCLUDED: [&str; 5] = [WORDS, WORD_CHANGES, PHRASES, PHRASE_CHANGES, "Cargo.lock"];

/// How many entries were added to and removed from each list since the last
/// push, what is staged included.
pub struct Counts {
    pub words: (usize, usize),
    pub phrases: (usize, usize),
}

/// Rewrites the word and phrase lists from what is staged and stages them.
pub fn refresh(root: &Path) -> Result<Counts> {
    let unpushed = Unpushed::read(root)?;
    let staged = unpushed.staged();
    let (words, phrases) = unpushed.changes(&staged);
    // The changes are written even when there are none: what the file lists
    // otherwise is pushed already.
    let write = |file: &str, lines: String| write(&root.join(file), &lines);
    write(WORDS, lines(sorted(&staged.words)))?;
    write(PHRASES, lines(sorted(&staged.phrases)))?;
    let all = |c: &Changes| lines(c.lines().iter().map(String::as_str));
    write(WORD_CHANGES, all(&words))?;
    write(PHRASE_CHANGES, all(&phrases))?;
    let add = ["add", "--", WORDS, WORD_CHANGES, PHRASES, PHRASE_CHANGES];
    crate::version::git(root, &add)?;
    Ok(Counts {
        words: words.counts(),
        phrases: phrases.counts(),
    })
}

fn sorted<'a>(entries: &HashSet<&'a str>) -> impl Iterator<Item = &'a str> {
    let mut sorted: Vec<&str> = entries.iter().copied().collect();
    sorted.sort_by_cached_key(|&entry| order(entry));
    sorted.into_iter()
}

/// Alphabetical whatever the case, so `macOS` sits among the m's rather than
/// after every capital. Entries that differ only in case put capitals first.
fn order(entry: &str) -> (String, &str) {
    (entry.to_lowercase(), entry)
}

fn excluded(path: &str) -> bool {
    EXCLUDED.contains(&path) || path.ends_with("/Cargo.lock")
}

/// Rust and TOML strings use backslash escapes.
fn uses_escapes(path: &str) -> bool {
    path.ends_with(".rs") || path.ends_with(".toml")
}

fn lines<'a>(items: impl Iterator<Item = &'a str>) -> String {
    items.map(|w| format!("{w}\n")).collect()
}

/// Temp file then rename, so an interrupted run never leaves half a list.
fn write(path: &Path, text: &str) -> Result<()> {
    let temp = path.with_extension("txt.tmp");
    std::fs::write(&temp, text).with_context(|| format!("could not write {}", temp.display()))?;
    std::fs::rename(&temp, path).with_context(|| format!("could not replace {}", path.display()))
}

#[cfg(test)]
#[path = "word_list_tests.rs"]
mod tests;
