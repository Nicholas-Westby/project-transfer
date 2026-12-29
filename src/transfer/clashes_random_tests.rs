//! Names that clash on the receiving disk, against many made-up pairs of
//! copies: nothing goes without a word, neither by the push nor by what a
//! check and a transfer back make of it afterwards.

use super::random_tests::{Rng, join, last, parent};
use super::tests::{holdable, man, names, rels};
use super::*;
use crate::plain::fold;
use crate::transfer::baseline::{Baseline, expected};
use crate::transfer::changed::{Edits, Paths};
use crate::transfer::sync_count::{Tally, tally_folder};
use std::collections::BTreeMap;
use unicode_normalization::UnicodeNormalization;

/// Some are one name on Windows and on a Mac, and some on a Mac alone.
const NAMES: [&str; 9] = [
    "a", "A", "b", "ss", "SS", "\u{df}", "\u{c9}", "\u{e9}", "e\u{301}",
];

/// What the sending computer has, which tells all names apart. Each file
/// has a size of its own, to know it by.
fn grow(rng: &mut Rng, at: &str, depth: usize, out: &mut Vec<Entry>) {
    let first = out.len();
    for name in NAMES {
        let rel = join(at, name);
        // A Mac lists such a name composed, so one that is alone here gets
        // that name by the next transfer back.
        let composed: String = rel.nfc().collect();
        let alone = composed != rel && !out[first..].iter().any(|e| e.rel == composed);
        if alone || !rng.chance(45) {
            continue;
        }
        let folder = depth < 2 && rng.chance(40);
        let kind = match folder {
            true => Kind::Dir,
            false => Kind::File {
                size: out.len() as u64 + 1,
                mtime_ms: 1,
                exec: false,
            },
        };
        out.push(Entry {
            rel: rel.clone(),
            kind,
        });
        if folder {
            grow(rng, &rel, depth + 1, out);
        }
    }
}

/// The receiving disk: one entry for all the names it takes for one, by
/// what it reads them as, each with its own name as it is spelled there.
struct Disk {
    os: Os,
    held: BTreeMap<String, (String, Kind)>,
    written: HashMap<String, String>,
}

impl Disk {
    fn key(&self, rel: &str) -> String {
        match self.os {
            Os::MacOs => fold(rel),
            _ => rel.to_lowercase(),
        }
    }

    /// Writes as `Applier` does: a name takes another case, and keeps what
    /// else is different in how it is spelled.
    fn write(&mut self, e: &Entry) {
        let (key, new) = (self.key(&e.rel), last(&e.rel));
        let old = self.held.get(&key).cloned();
        let composed = |name: &str| name.nfc().collect::<String>();
        let recased = |old: &str| {
            let (old, new) = (composed(old), composed(new));
            old != new && old.to_lowercase() == new.to_lowercase()
        };
        let name = match &old {
            Some((old, _)) if !recased(old) => old,
            _ => new,
        };
        let dirs = (&Kind::Dir, &Kind::Dir);
        if old
            .as_ref()
            .is_some_and(|(_, kind)| (kind, &e.kind) != dirs)
        {
            self.clear(&key);
        }
        self.held
            .insert(key.clone(), (name.to_owned(), e.kind.clone()));
        self.written.insert(key, new.to_owned());
    }

    fn clear(&mut self, key: &str) {
        self.held.retain(|k, _| !within(k, key));
    }

    /// Removes it, unless it was just written: then it gets that name.
    fn remove(&mut self, rel: &str) {
        let key = self.key(rel);
        match (self.written.get(&key), self.held.get_mut(&key)) {
            (Some(new), Some(held)) => held.0 = new.clone(),
            _ => self.clear(&key),
        }
    }

    /// As its computer lists it for the other one.
    fn listed(&self) -> Manifest {
        let mut spelled: HashMap<&str, String> = HashMap::new();
        let mut all = Vec::new();
        for (key, (name, kind)) in &self.held {
            let up = spelled.get(parent(key)).cloned().unwrap_or_default();
            let rel = match self.os {
                Os::MacOs => join(&up, &name.nfc().collect::<String>()),
                _ => join(&up, name),
            };
            spelled.insert(key, rel.clone());
            let kind = kind.clone();
            all.push(Entry { rel, kind });
        }
        man(all, &[])
    }
}

/// Some of what `src` has, from an earlier transfer: a few files as they
/// were then, and a few names in another case.
fn earlier(rng: &mut Rng, src: &Manifest, os: Os) -> Disk {
    let mut disk = Disk {
        os,
        held: BTreeMap::new(),
        written: HashMap::new(),
    };
    for e in &src.entries {
        let up = disk.key(parent(&e.rel));
        let room = up.is_empty() || matches!(disk.held.get(&up), Some((_, Kind::Dir)));
        if !room || disk.held.contains_key(&disk.key(&e.rel)) || !rng.chance(50) {
            continue;
        }
        let mut e = e.clone();
        // A Mac may hold it in either spelling, and lists it composed.
        e.rel = match os == Os::MacOs && rng.chance(50) {
            true => e.rel.nfd().collect(),
            false => e.rel.nfc().collect(),
        };
        let upper = e.rel.to_uppercase();
        if rng.chance(20) && upper.to_lowercase() == e.rel.to_lowercase() {
            e.rel = upper;
        }
        if let (Kind::File { size, .. }, true) = (&mut e.kind, rng.chance(20)) {
            *size += 1_000;
        }
        disk.write(&e);
    }
    disk.written.clear();
    disk
}

const NONE: Edits = Edits {
    added: Vec::new(),
    changed: Vec::new(),
    removed: Vec::new(),
};

/// What a check lists as changed on either side since `both`.
fn check(here: (&Manifest, Os), there: (&Manifest, Os), both: &Baseline) -> Paths {
    let mut paths = Paths {
        folder: "x".into(),
        ..Default::default()
    };
    tally_folder(
        &mut Tally::default(),
        Some(here.0),
        Some(there.0),
        &HashSet::new(),
        Some(both),
        (here.1, there.1),
        Some(&mut paths),
    );
    paths.sort();
    paths
}

#[test]
fn nothing_goes_without_a_word_where_names_clash() {
    let (mut behind, mut there_first) = (0, 0);
    for seed in 1..=2_000u64 {
        for os in [Os::Windows, Os::MacOs] {
            let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            let mut all = Vec::new();
            grow(&mut rng, "", 0, &mut all);
            let src = man(all, &[]);
            let mut disk = earlier(&mut rng, &src, os);
            let before = disk.listed();
            let h = holdable(&src, &before, Os::Linux, os);
            for c in &h.plan.changes {
                match c {
                    Change::RemoveFile(rel) | Change::RemoveDir { rel, .. } => disk.remove(rel),
                    c => disk.write(written(c).unwrap()),
                }
            }
            let after = disk.listed();
            let case = || {
                let all =
                    |m: &Manifest| m.entries.iter().map(|e| e.rel.clone()).collect::<Vec<_>>();
                format!(
                    "seed {seed} on {os:?}\nhere {:?}\nthere {:?}\nafter {:?}\nplan {:?}\nskipped {:?}",
                    all(&src),
                    all(&before),
                    all(&after),
                    rels(&h.plan),
                    h.skipped
                )
            };
            let skipped = names(&h.skipped);
            // What isn't told is there, by its own name.
            for e in &src.entries {
                let goes = !skipped.contains(&e.rel.as_str());
                assert_eq!(after.entries.contains(e), goes, "{:?} {}", e.rel, case());
                let was = before.entries.iter().any(|b| b.rel == e.rel);
                assert!(goes || !was, "{:?} was there first {}", e.rel, case());
                there_first += u32::from(was);
            }
            behind += u32::from(!skipped.is_empty());

            // The next check has no change of the other computer's, and
            // what was told as this one's, whichever of the two looks. So it
            // does by the record of an older version, which has them all.
            let files = src.entries.iter().filter(|e| e.kind != Kind::Dir);
            let files = files.filter(|e| skipped.contains(&e.rel.as_str()));
            let mut new = Edits {
                added: files.map(|e| format!("x/{}", e.rel)).collect(),
                ..Default::default()
            };
            new.added.sort();
            for told in [&h.skipped[..], &[]] {
                let both: Baseline = expected(&src, None, told).into_iter().collect();
                let there = check((&src, Os::Linux), (&after, os), &both);
                assert_eq!((&there.here, &there.there), (&new, &NONE), "{}", case());
                let here = check((&after, os), (&src, Os::Linux), &both);
                assert_eq!((&here.there, &here.here), (&new, &NONE), "{}", case());
            }

            // And a transfer back takes nothing.
            let back = holdable(&after, &src, os, Os::Linux);
            assert_eq!(rels(&back.plan), [""; 0], "{}", case());
        }
    }
    // Or the copies would no longer test what they are for.
    assert!(
        behind > 1_000 && there_first > 5_000,
        "{behind} {there_first}"
    );
}
