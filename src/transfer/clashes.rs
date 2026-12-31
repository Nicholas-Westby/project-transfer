//! Names that one computer's disk keeps apart and the other's takes for one:
//! which of them a transfer copies, and which of them it leaves alone.

use super::unholdable::own_reason;
use crate::manifest::{Entry, Kind, Manifest};
use crate::model::Os;
use crate::plain::fold;
use std::collections::{HashMap, HashSet};
use unicode_normalization::{UnicodeNormalization, is_nfc};

/// `name` as a disk of `os` reads it: alike for two that it takes for one.
pub(super) fn on_disk(name: &str, os: Os) -> String {
    match os {
        Os::Linux => name.to_owned(),
        Os::Windows if name.is_ascii() => name.to_ascii_lowercase(),
        // NTFS takes no two names for one that this keeps apart. It tells
        // the two spellings of an accent from each other, and "ß" from "ss".
        // Sign by sign, as `str::to_lowercase` ends a word in a sigma of its
        // own, which NTFS takes for another one.
        Os::Windows => name.chars().flat_map(char::to_lowercase).collect(),
        Os::MacOs => fold(name),
    }
}

/// How two names that a disk takes for one differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Apart {
    /// By case alone.
    Case,
    /// By how their accents are stored: the two look the same wherever they
    /// are shown.
    Accents,
    /// By more, as a Mac takes "ß" for "ss".
    Letters,
}

impl Apart {
    pub fn of(name: &str, other: &str) -> Apart {
        let on_windows = |name| on_disk(name, Os::Windows);
        if name.to_lowercase() == other.to_lowercase() || on_windows(name) == on_windows(other) {
            Apart::Case
        } else if name.nfc().eq(other.nfc()) {
            Apart::Accents
        } else {
            Apart::Letters
        }
    }
}

/// The folder `rel` is in, and its name there.
fn split(rel: &str) -> (&str, &str) {
    rel.rsplit_once('/').unwrap_or(("", rel))
}

/// The names of `src` that stay behind, each with why: a disk of `os` takes
/// it for one with another in the same folder, and that one goes. A name that
/// `dst` has to the letter never makes room for a new one: written over, it
/// would look removed there, and the next transfer from there would remove it
/// here too, where the last copy is.
pub(super) fn behind<'a>(src: &'a Manifest, dst: &Manifest, os: Os) -> HashMap<&'a str, String> {
    let mut behind = HashMap::new();
    if !os.ignores_case() {
        return behind;
    }
    let mut alike: HashMap<(&str, String), Vec<&str>> = HashMap::new();
    for e in &src.entries {
        if own_reason(e, os).is_none() {
            let (dir, name) = split(&e.rel);
            alike
                .entry((dir, on_disk(name, os)))
                .or_default()
                .push(&e.rel);
        }
    }
    alike.retain(|_, rels| rels.len() > 1);
    if alike.is_empty() {
        return behind;
    }
    // The folder may be about to change its own spelling.
    let place = |rel| {
        let (dir, name) = split(rel);
        (on_disk(dir, os), name.to_owned())
    };
    let there: HashSet<_> = dst.entries.iter().map(|e| place(&e.rel)).collect();
    for rels in alike.into_values() {
        let (held, new): (Vec<&str>, Vec<&str>) =
            rels.into_iter().partition(|r| there.contains(&place(r)));
        // A Mac lists an accent composed, however it was sent, so the other
        // spelling would look removed there.
        let composed = || new.iter().find(|r| os == Os::MacOs && is_nfc(split(r).1));
        let goes = held.first().or_else(composed).or(new.first());
        let Some(&goes) = goes else { continue };
        let which = match held.is_empty() {
            true => "is copied instead".to_owned(),
            false => format!("the copy on {} already has", called(os)),
        };
        for rel in new.into_iter().filter(|r| *r != goes) {
            behind.insert(rel, format!("{}, which {which}.", apart(rel, goes)));
        }
    }
    behind
}

/// The names of `dst` that `src`, a copy on `os`, can't hold beside one it
/// has, each with why it stays: that it isn't in `src` says nothing about
/// whether it should go. One that is alone in `dst` isn't among them, as
/// there the name itself was changed and the old one goes.
pub(super) fn beside<'a>(src: &Manifest, dst: &'a Manifest, os: Os) -> HashMap<&'a str, String> {
    let mut stay = HashMap::new();
    if !os.ignores_case() {
        return stay;
    }
    let mut alike: HashMap<String, Vec<&str>> = HashMap::new();
    for e in &dst.entries {
        alike.entry(on_disk(&e.rel, os)).or_default().push(&e.rel);
    }
    alike.retain(|_, rels| rels.len() > 1);
    if alike.is_empty() {
        return stay;
    }
    for e in &src.entries {
        for rel in alike.get(&on_disk(&e.rel, os)).into_iter().flatten() {
            let (apart, copy) = (apart(rel, &e.rel), called(os));
            let why =
                format!("{apart}. The copy on {copy} can't hold both, so it is left in place.");
            stay.insert(*rel, why);
        }
    }
    // What it has to the letter it can hold.
    for e in &src.entries {
        stay.remove(e.rel.as_str());
    }
    stay
}

/// Tells why a file or link of the other computer stays behind where `dst`,
/// on a disk of `os`, has an ignored folder under its name: writing it would
/// remove the folder with all that is in it, which no preview counts.
pub(super) fn ignored(dst: &Manifest, os: Os) -> impl Fn(&Entry) -> Option<String> {
    let dirs: HashSet<String> = dst.ignored_dirs.iter().map(|d| on_disk(d, os)).collect();
    move |e| {
        let taken = !dirs.is_empty() && e.kind != Kind::Dir && dirs.contains(&on_disk(&e.rel, os));
        taken.then(|| {
            "An ignored folder has this name where it would go, and it stays. Rename one of the \
             two to copy this."
                .to_owned()
        })
    }
}

/// How `rel` differs from `other`, to begin a sentence with.
fn apart(rel: &str, other: &str) -> String {
    match Apart::of(rel, other) {
        Apart::Case => format!("It differs only by case from `{other}`"),
        Apart::Accents => format!("Only how its accents are stored sets it apart from `{other}`"),
        Apart::Letters => format!("A Mac takes it for the same name as `{other}`"),
    }
}

/// `os` in "the copy on …".
fn called(os: Os) -> &'static str {
    match os {
        Os::MacOs => "the Mac",
        Os::Windows => "Windows",
        Os::Linux => "Linux",
    }
}
