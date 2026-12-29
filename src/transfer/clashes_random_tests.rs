//! Names that clash on the receiving disk, against many made-up pairs of
//! copies: nothing goes without a word, neither by the push nor by what a
//! check and a transfer back make of it afterwards.

use super::random_tests::{Rng, join, last, parent};
use super::tests::{holdable, man, names, rels};
use super::*;
use crate::plain::fold;
use crate::transfer::baseline::{Baseline, expected};
use crate::transfer::changed::{Edits, Paths};
use crate::transfer::clashes::on_disk;
use crate::transfer::preview::under_any;
use crate::transfer::sync_count::{Tally, tally_folder};
use std::collections::BTreeMap;
use unicode_normalization::UnicodeNormalization;

/// Some are one name on Windows and on a Mac, and some on a Mac alone.
const NAMES: [&str; 9] = [
    "a",
    "A",
    "ss",
    "SS",
    "\u{df}",
    "\u{f6}\u{df}",
    "\u{c9}",
    "\u{e9}",
    "e\u{301}",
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
    /// Set up to tell case apart, which no scan says of a disk.
    strict: bool,
    held: BTreeMap<String, (String, Kind)>,
    written: HashMap<String, String>,
}

impl Disk {
    fn key(&self, rel: &str) -> String {
        match (self.os, self.strict) {
            (Os::MacOs, false) => fold(rel),
            // Such a Mac still opens a name by either form of an accent.
            (Os::MacOs, true) => rel.nfc().collect(),
            (_, false) => rel.to_lowercase(),
            (_, true) => rel.to_owned(),
        }
    }

    /// Does what a transfer has its computer do: what is written, then what
    /// goes, then the names that have to be told. `goes` leaves lines out,
    /// or has them fail.
    fn run(&mut self, h: &Holdable, goes: impl Fn(&Change) -> bool) {
        for c in h.plan.changes.iter().filter(|c| goes(c)) {
            let Some(e) = written(c) else {
                self.remove(c.rel());
                continue;
            };
            if let (Some(old), Kind::Dir) = (h.renamed.get(&e.rel), &e.kind) {
                self.write(&Entry {
                    rel: old.clone(),
                    kind: Kind::Dir,
                });
            }
            self.write(e);
        }
        for c in h.plan.changes.iter().filter(|c| goes(c)) {
            if let Some(old) = h.renamed.get(c.rel()) {
                self.remove(old);
            }
        }
    }

    /// Writes as `Applier` does: a name takes another case, and keeps what
    /// else is different in how it is spelled, unless a folder goes for a
    /// file or a file for a folder.
    fn write(&mut self, e: &Entry) {
        let (key, new) = (self.key(&e.rel), last(&e.rel));
        let old = self.held.get(&key).cloned();
        let composed = |name: &str| name.nfc().collect::<String>();
        let recased = |old: &str| {
            let (old, new) = (composed(old), composed(new));
            old != new && old.to_lowercase() == new.to_lowercase()
        };
        let folder = |kind: &Kind| *kind == Kind::Dir;
        let name = match &old {
            Some((old, kind)) if !recased(old) && folder(kind) == folder(&e.kind) => old,
            _ => new,
        };
        if old
            .as_ref()
            .is_some_and(|(_, kind)| !(folder(kind) && folder(&e.kind)))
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

    /// Removes it, unless it was just written: then it gets that name, where
    /// the disk holds it as it is told of it.
    fn remove(&mut self, rel: &str) {
        let key = self.key(rel);
        match (self.written.get(&key), self.held.get_mut(&key)) {
            (Some(new), Some(held)) if held.0.nfc().eq(last(rel).nfc()) => held.0 = new.clone(),
            (Some(_), Some(_)) => {}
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
fn earlier(rng: &mut Rng, src: &Manifest, os: Os, strict: bool) -> Disk {
    let mut disk = Disk {
        os,
        strict,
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
        let upper = join(parent(&e.rel), &last(&e.rel).to_uppercase());
        let free = !disk.held.contains_key(&disk.key(&upper)) || !strict;
        if rng.chance(20) && free && upper.to_lowercase() == e.rel.to_lowercase() {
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
            let mut disk = earlier(&mut rng, &src, os, false);
            let before = disk.listed();
            let h = holdable(&src, &before, Os::Linux, os);
            disk.run(&h, |_| true);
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

/// A line that is left out or fails leaves the file it is about alone, and a
/// file that no line is about stays too: also on a disk that tells more names
/// apart than such a computer's usually does.
#[test]
fn a_file_goes_only_where_a_line_about_it_did() {
    let (mut stayed, mut renamed) = (0, 0);
    for seed in 1..=1_000u64 {
        for (os, strict) in [
            (Os::Windows, false),
            (Os::Windows, true),
            (Os::MacOs, false),
            (Os::MacOs, true),
        ] {
            let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            let mut all = Vec::new();
            grow(&mut rng, "", 0, &mut all);
            let old = man(all, &[]);
            let mut disk = earlier(&mut rng, &old, os, strict);
            let src = later(&mut rng, &old);
            let before = disk.listed();
            let h = holdable(&src, &before, Os::Linux, os);
            let out: HashSet<&str> = h.plan.changes.iter().map(Change::rel).collect();
            let out: HashSet<&str> = out.into_iter().filter(|_| rng.chance(30)).collect();
            let goes = |c: &Change| !under_any(c.rel(), |p| out.contains(p));
            disk.run(&h, goes);

            let ran = || h.plan.changes.iter().filter(|c| goes(c));
            for was in before.entries.iter().filter(|e| e.kind != Kind::Dir) {
                let told = ran().any(|c| match c {
                    Change::RemoveFile(rel) | Change::RemoveDir { rel, .. } => {
                        within(&was.rel, rel)
                    }
                    c => {
                        let new = on_disk(c.rel(), os);
                        let whole = !c.is_dir() && within(&on_disk(&was.rel, os), &new);
                        whole || on_disk(&was.rel, os) == new
                    }
                });
                if told {
                    continue;
                }
                stayed += 1;
                let now = disk.held.get(&disk.key(&was.rel)).map(|(_, kind)| kind);
                assert_eq!(
                    now,
                    Some(&was.kind),
                    "{:?} went, seed {seed} on {os:?} strict {strict}\nhere {:?}\nthere {:?}\n\
                     plan {:?}\nrenamed {:?}\nleft out {out:?}",
                    was.rel,
                    src.entries.iter().map(|e| &e.rel).collect::<Vec<_>>(),
                    before.entries.iter().map(|e| &e.rel).collect::<Vec<_>>(),
                    rels(&h.plan),
                    h.renamed
                );
            }
            renamed += h.renamed.len();

            // With every line in, the next transfer finds nothing to do. A
            // Mac lists a name composed, whatever it was sent as.
            if !strict {
                disk.written.clear();
                let whole = holdable(&src, &disk.listed(), Os::Linux, os);
                disk.run(&whole, |_| true);
                let again = holdable(&src, &disk.listed(), Os::Linux, os);
                let as_sent = |rel: &&str| os != Os::MacOs || rel.nfc().eq(rel.chars());
                let left = again.plan.changes.iter().map(Change::rel).filter(as_sent);
                assert_eq!(
                    left.collect::<Vec<_>>(),
                    [""; 0],
                    "seed {seed} on {os:?}: {:?}",
                    rels(&whole.plan)
                );
            }
        }
    }
    assert!(stayed > 3_000 && renamed > 500, "{stayed} {renamed}");
}

/// `m` a while later: some names spelled another way, some files changed and
/// some gone.
fn later(rng: &mut Rng, m: &Manifest) -> Manifest {
    let mut now: HashMap<&str, String> = HashMap::new();
    let mut all: BTreeMap<String, Kind> = BTreeMap::new();
    for e in &m.entries {
        let up = now.get(parent(&e.rel)).cloned().unwrap_or_default();
        let room = parent(&e.rel).is_empty() || all.get(&up) == Some(&Kind::Dir);
        if !room || rng.chance(10) {
            continue;
        }
        let name = last(&e.rel);
        let other = match name {
            "ss" | "SS" => "\u{df}".to_owned(),
            "\u{df}" => "Ss".to_owned(),
            "\u{f6}\u{df}" => "\u{f6}ss".to_owned(),
            _ if rng.chance(50) => name.to_uppercase(),
            _ => name.nfd().collect(),
        };
        let rel = join(&up, if rng.chance(50) { &other } else { name });
        let mut kind = e.kind.clone();
        if let (Kind::File { size, .. }, true) = (&mut kind, rng.chance(50)) {
            *size += 2_000;
        }
        // Two may have come to one name.
        all.entry(rel).or_insert_with_key(|rel| {
            now.insert(&e.rel, rel.clone());
            kind
        });
    }
    let entry = |(rel, kind)| Entry { rel, kind };
    man(all.into_iter().map(entry).collect(), &[])
}
