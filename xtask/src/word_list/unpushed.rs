//! What the commits that no remote has yet change in the lists, one by one.
//! A push publishes each of them, so a word that one adds and the next takes
//! out again still counts, as added and as removed.

use super::files::{self, Blob, Edits};
use super::order;
use super::tally::{Lists, Tally};
use crate::version::git;
use crate::words::Found;
use anyhow::{Context, Result};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::ErrorKind;
use std::path::Path;

/// Entries of one list that were added and removed.
#[derive(Default)]
pub struct Changes<'a>(BTreeSet<(&'a str, bool)>);

impl<'a> Changes<'a> {
    /// Adds what a commit changes that has `after` where its parents have
    /// `before`. A merge adds what none of them has and removes what all had.
    pub fn step(&mut self, before: &[&HashSet<&'a str>], after: &HashSet<&'a str>) {
        let new = |e: &&&str| !before.iter().any(|b| b.contains(*e));
        self.0.extend(after.iter().filter(new).map(|e| (*e, false)));
        let Some((first, others)) = before.split_first() else {
            return;
        };
        let gone = |e: &&&str| !after.contains(*e) && others.iter().all(|b| b.contains(*e));
        self.0.extend(first.iter().filter(gone).map(|e| (*e, true)));
    }

    /// `+entry` for each new entry and `-entry` for each gone one, in list
    /// order. One that came and went has both.
    pub fn lines(&self) -> Vec<String> {
        let mut all: Vec<_> = self.0.iter().collect();
        all.sort_by_cached_key(|(e, gone)| (order(e), *gone));
        let sign = |gone| if gone { '-' } else { '+' };
        all.iter()
            .map(|(e, gone)| format!("{}{e}", sign(*gone)))
            .collect()
    }

    /// How many were added and how many removed.
    pub fn counts(&self) -> (usize, usize) {
        let removed = self.0.iter().filter(|(_, gone)| *gone).count();
        (self.0.len() - removed, removed)
    }
}

/// A commit and its parents, by their ids.
type Commit = (String, Vec<String>);

/// What is staged, the commits before it that no remote has, and what the
/// files of both hold.
pub struct Unpushed {
    staged: Vec<Blob>,
    /// The parents of the commit being made.
    parents: Vec<String>,
    /// Oldest first.
    commits: Vec<Commit>,
    /// All files of each commit that the rest are worked out from.
    whole: HashMap<String, Vec<Blob>>,
    edits: HashMap<String, Edits>,
    found: HashMap<Blob, Found>,
}

impl Unpushed {
    pub fn read(root: &Path) -> Result<Unpushed> {
        let staged = files::staged(root)?;
        let parents = parents(root)?;
        let commits = commits(root, &parents)?;
        let own: HashSet<&String> = commits.iter().map(|(id, _)| id).collect();
        let before = commits.iter().flat_map(|(_, parents)| parents);
        let before = before.chain(&parents).filter(|id| !own.contains(id));
        let first = commits.iter().filter(|(_, parents)| parents.is_empty());
        let mut whole = HashMap::new();
        for id in before.chain(first.map(|(id, _)| id)) {
            if !whole.contains_key(id) {
                whole.insert(id.clone(), files::of_commit(root, id)?);
            }
        }
        let pairs = commits.iter().filter_map(|(id, p)| Some((id, p.first()?)));
        let edits = files::edits(root, pairs)?;
        let edited = edits.values().flat_map(|e| e.gone.iter().chain(&e.new));
        let all = staged.iter().chain(whole.values().flatten()).chain(edited);
        let found = files::read(root, all.cloned().collect())?;
        Ok(Unpushed {
            staged,
            parents,
            commits,
            whole,
            edits,
            found,
        })
    }

    pub fn staged(&self) -> Lists<'_> {
        self.tally(&self.staged).lists()
    }

    /// What the commits and then the `staged` files change in the words and
    /// in the phrases. It goes by the files of each commit, not by the lists
    /// in it: a commit made without the hook has old ones.
    pub fn changes<'a>(&'a self, staged: &Lists<'a>) -> (Changes<'a>, Changes<'a>) {
        let (mut words, mut phrases) = (Changes::default(), Changes::default());
        let mut step = |before: Vec<&Lists<'a>>, after: &Lists<'a>| {
            let of_words: Vec<_> = before.iter().map(|b| &b.words).collect();
            words.step(&of_words, &after.words);
            let of_phrases: Vec<_> = before.iter().map(|b| &b.phrases).collect();
            phrases.step(&of_phrases, &after.phrases);
        };
        let whole = self.whole.iter().map(|(id, files)| {
            let tally = self.tally(files);
            (id, (tally.lists(), tally))
        });
        let mut known: HashMap<&String, (Lists, Tally)> = whole.collect();
        for (id, parents) in &self.commits {
            if let Some(first) = parents.first() {
                let mut tally = known[first].1.clone();
                if let Some(edits) = self.edits.get(id) {
                    self.count(&mut tally, &edits.gone, -1);
                    self.count(&mut tally, &edits.new, 1);
                }
                known.insert(id, (tally.lists(), tally));
            }
            step(parents.iter().map(|p| &known[p].0).collect(), &known[id].0);
        }
        step(self.parents.iter().map(|p| &known[p].0).collect(), staged);
        (words, phrases)
    }

    fn tally(&self, files: &[Blob]) -> Tally<'_> {
        let mut tally = Tally::default();
        self.count(&mut tally, files, 1);
        tally
    }

    fn count<'a>(&'a self, tally: &mut Tally<'a>, files: &[Blob], by: i32) {
        for file in files {
            tally.count(&self.found[file], by);
        }
    }
}

/// The commits that the one being made follows: the last one and, in a merge
/// that had conflicts, those merged in, which are only noted until then.
fn parents(root: &Path) -> Result<Vec<String>> {
    let Ok(head) = git(root, &["rev-parse", "--verify", "--quiet", "HEAD"]) else {
        return Ok(Vec::new());
    };
    let noted = git(root, &["rev-parse", "--git-path", "MERGE_HEAD"])?;
    let merged = match std::fs::read_to_string(root.join(noted.trim_end())) {
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        read => read.context("could not read git's MERGE_HEAD")?,
    };
    let all = head.lines().chain(merged.lines());
    Ok(all.map(String::from).collect())
}

/// Those that lead to `tips` and that no remote has.
fn commits(root: &Path, tips: &[String]) -> Result<Vec<Commit>> {
    let remote = git(root, &["for-each-ref", "--count=1", "refs/remotes"])?;
    // In a clone that knows no remote, nothing says what was pushed. All of
    // history would count, so there it is only what is staged.
    if remote.is_empty() || tips.is_empty() {
        return Ok(Vec::new());
    }
    let mut args = vec!["rev-list", "--reverse", "--topo-order", "--parents"];
    args.extend(tips.iter().map(String::as_str));
    args.extend(["--not", "--remotes"]);
    let listed = git(root, &args)?;
    let commit = |line: &str| {
        let mut ids = line.split(' ').map(String::from);
        Some((ids.next()?, ids.collect()))
    };
    Ok(listed.lines().filter_map(commit).collect())
}
