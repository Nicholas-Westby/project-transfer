//! A folder renamed only in case, against many made-up pairs of copies:
//! what a plan removes from it must be what `compare` removes from a copy
//! whose folders already have the source's spelling.

use super::tests::{d, f, holdable, man, rels};
use super::*;
use crate::manifest::compare;
use std::collections::{BTreeMap, BTreeSet};

/// The same numbers on every run, so a failure can be run again.
pub(super) struct Rng(pub(super) u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    pub(super) fn chance(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }

    fn spell(&mut self, name: &str) -> String {
        match self.below(3) {
            0 => name.to_string(),
            1 => name.to_uppercase(),
            _ => name[..1].to_uppercase() + &name[1..],
        }
    }

    /// (path in lower case, is a folder) under `at`, parents first.
    fn grow(&mut self, at: &str, depth: usize, out: &mut Vec<(String, bool)>) {
        for name in ["a", "b", "data", "sub", "x.txt"] {
            if !self.chance(45) {
                continue;
            }
            let path = join(at, name);
            let is_dir = depth < 3 && self.chance(55);
            out.push((path.clone(), is_dir));
            if is_dir {
                self.grow(&path, depth + 1, out);
            }
        }
    }
}

pub(super) fn parent(p: &str) -> &str {
    p.rfind('/').map_or("", |i| &p[..i])
}

pub(super) fn last(p: &str) -> &str {
    p.rfind('/').map_or(p, |i| &p[i + 1..])
}

pub(super) fn join(parent: &str, name: &str) -> String {
    match parent {
        "" => name.to_string(),
        _ => format!("{parent}/{name}"),
    }
}

/// (path in lower case, is a folder, its files, its ignored files).
type Lines = BTreeSet<(String, bool, u64, u64)>;

fn removals(p: &Plan) -> Lines {
    let line = |c: &Change| match c {
        Change::RemoveFile(r) => Some((r.to_lowercase(), false, 0, 0)),
        Change::RemoveDir {
            rel,
            files,
            ignored,
        } => Some((rel.to_lowercase(), true, *files, *ignored)),
        _ => None,
    };
    p.changes.iter().filter_map(line).collect()
}

/// One pair of copies in which no entry changed kind: the source, the
/// receiving copy, and that copy spelled as the source spells what both
/// have.
fn pair(seed: u64) -> (Manifest, Manifest, Manifest) {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut both = Vec::new();
    rng.grow("", 0, &mut both);
    let mut src_of: BTreeMap<String, String> = BTreeMap::new();
    let mut src = Vec::new();
    for (p, is_dir) in &both {
        let up = src_of.get(parent(p)).cloned().unwrap_or_default();
        let s = join(&up, &rng.spell(last(p)));
        src_of.insert(p.clone(), s.clone());
        src.push(if *is_dir { d(&s) } else { f(&s) });
    }
    // The receiving copy: without some of it, and with entries of its own.
    let mut there: Vec<(String, bool, bool)> = Vec::new();
    let mut dropped: Vec<String> = Vec::new();
    for (p, is_dir) in &both {
        if dropped.iter().any(|t| within(p, t)) {
            continue;
        }
        match rng.chance(15) {
            true => dropped.push(p.clone()),
            false => there.push((p.clone(), *is_dir, true)),
        }
    }
    let dirs: Vec<String> = std::iter::once(String::new())
        .chain(there.iter().filter(|t| t.1).map(|t| t.0.clone()))
        .collect();
    for dir in dirs {
        for name in ["gone", "old", "zz"] {
            if !rng.chance(30) {
                continue;
            }
            let p = join(&dir, name);
            let is_dir = rng.chance(50);
            there.push((p.clone(), is_dir, false));
            if is_dir {
                let mut inside = Vec::new();
                rng.grow(&p, 2, &mut inside);
                there.extend(inside.into_iter().map(|(p, d)| (p, d, false)));
            }
        }
    }
    there.sort();
    let mut dst_of: BTreeMap<String, String> = BTreeMap::new();
    let mut ideal_of: BTreeMap<String, String> = BTreeMap::new();
    let (mut dst, mut ideal) = (Vec::new(), Vec::new());
    let mut own: BTreeMap<String, u64> = BTreeMap::new();
    for (p, is_dir, shared) in &there {
        let theirs = src_of.get(p).map(|s| last(s).to_string());
        let name = match &theirs {
            Some(s) if rng.chance(60) => s.clone(),
            _ => rng.spell(last(p)),
        };
        let spelled = join(&dst_of.get(parent(p)).cloned().unwrap_or_default(), &name);
        dst_of.insert(p.clone(), spelled.clone());
        let up = ideal_of.get(parent(p)).cloned().unwrap_or_default();
        let as_source = match (&theirs, shared) {
            (Some(s), true) => join(&up, s),
            _ => join(&up, &name),
        };
        ideal_of.insert(p.clone(), as_source.clone());
        let entry = |rel: &str| if *is_dir { d(rel) } else { f(rel) };
        dst.push(entry(&spelled));
        ideal.push(entry(&as_source));
        if *is_dir {
            own.insert(p.clone(), rng.below(3));
        }
    }
    own.insert(String::new(), rng.below(3));
    // A folder's count of ignored files holds those of the folders in it.
    let total = |p: &str| -> u64 {
        let inside = own.iter().filter(|(q, _)| p.is_empty() || within(q, p));
        inside.map(|(_, n)| *n).sum()
    };
    let counted = |spelling: &BTreeMap<String, String>| -> BTreeMap<String, u64> {
        own.keys()
            .map(|p| (spelling.get(p).cloned().unwrap_or_default(), total(p)))
            .filter(|(_, n)| *n > 0)
            .collect()
    };
    let (mut dst, mut ideal) = (man(dst, &[]), man(ideal, &[]));
    dst.ignored_in_dir = counted(&dst_of);
    ideal.ignored_in_dir = counted(&ideal_of);
    (man(src, &[]), dst, ideal)
}

#[test]
fn what_goes_from_a_renamed_folder_is_what_goes_from_one_already_renamed() {
    let mut with_renames = 0;
    for seed in 1..=3_000u64 {
        let (src, dst, ideal) = pair(seed);
        let h = holdable(&src, &dst, Os::MacOs, Os::MacOs);
        let got = removals(&h.plan);
        assert!(h.replaced.is_empty() && h.left_in_place.is_empty());
        let paths = |m: &Manifest| m.entries.iter().map(|e| e.rel.clone()).collect::<Vec<_>>();
        assert_eq!(
            got,
            removals(&compare(&src, &ideal)),
            "seed {seed}\nsource {:?}\ncopy {:?}\nplan {:?}",
            paths(&src),
            paths(&dst),
            rels(&h.plan)
        );
        // Nothing the source has under any spelling goes, nor anything
        // inside a folder that does.
        let has: BTreeSet<String> = src.entries.iter().map(|e| e.rel.to_lowercase()).collect();
        for (rel, ..) in &got {
            assert!(!has.iter().any(|s| within(s, rel)), "seed {seed}: {rel}");
        }
        let renamed = |c: &Change| matches!(c, Change::RemoveDir { rel, .. } if has.contains(&rel.to_lowercase()));
        with_renames += u64::from(compare(&src, &dst).changes.iter().any(renamed));
    }
    // Or the pairs would no longer test what they are for.
    assert!(with_renames > 300, "{with_renames}");
}
