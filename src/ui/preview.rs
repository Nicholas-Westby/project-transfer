//! The preview: what a push or pull will change, before anything is written.

use super::widgets::plural;
use crate::manifest::Change;
use crate::model::Direction;
use crate::transfer::chosen::lump;
use crate::transfer::{Apart, FolderPreview, Preview};
use crate::viewer::Copies;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Groups {
    pub added: Vec<Line>,
    pub changed: Vec<Line>,
    pub timestamp_only: Vec<Line>,
    pub removed: Vec<Line>,
}

/// One line of a list, and the path it is about, so it can be ignored.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Its folder's index in `Preview::folders`.
    pub folder: usize,
    /// The path inside that folder; for a collapsed folder, the folder.
    pub rel: String,
    pub is_dir: bool,
    pub text: String,
    /// False for an entry another computer has where this one writes
    /// something of another kind: leaving out only that entry would let
    /// what takes its place through, unseen.
    pub ignorable: bool,
    /// Which copies of the file the viewer shows for this line; None when
    /// it is not about one file.
    pub copies: Option<Copies>,
    /// The path the line's box ticks or unticks: its own, or for an entry
    /// that something else replaces, the path of what replaces it.
    pub tick_rel: Option<String>,
    pub tick: Tick,
}

/// A line's box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    /// The transfer makes the change.
    On,
    /// Unticked: the transfer leaves the path as it is.
    Off,
    /// Left as it is with the unticked folder it is in, so it can't be
    /// ticked on its own.
    Under,
}

/// The box of the line about `rel` in `f`.
pub fn tick_of(f: &FolderPreview, rel: &str) -> Tick {
    if f.unticked.contains(rel) {
        Tick::Off
    } else if f.is_unticked(rel) {
        Tick::Under
    } else {
        Tick::On
    }
}

/// How many files the transfer touches, in the same unit as the counts row:
/// files inside a removed folder count one by one.
pub fn file_count(p: &Preview) -> u64 {
    let c = p.counts();
    c.added + c.changed + c.timestamp_only + c.removed_files
}

/// What a list titled `title` holds, for its header: `files` of them and
/// the folders among its `lines`. A folder that goes is told of by its
/// files, unless it has none.
pub fn held(title: &str, files: u64, lines: &[Line]) -> String {
    let folder = |l: &&Line| l.is_dir && l.tick == Tick::On && lump(&l.rel).is_none();
    let folders = lines.iter().filter(folder).count() as u64;
    let named = plural(folders, "folder", "folders");
    let files_named = plural(files, "file", "files");
    match (files, folders) {
        (0, 1..) => named,
        (_, 1..) if title == "Added" => format!("{files_named}, {named}"),
        _ => files_named,
    }
}

/// "6 file changes" or, where no file does, "1 folder change".
pub fn changes(files: u64, folders: u64) -> String {
    match (files, folders) {
        (0, 1..) => plural(folders, "folder change", "folder changes"),
        _ => plural(files, "file change", "file changes"),
    }
}

pub fn confirm_label(p: &Preview, peer: &str) -> String {
    let changes = changes(file_count(p), p.counts().folders);
    match p.request.direction {
        Direction::Push => format!("Push {changes} to {peer}"),
        Direction::Pull => format!("Pull {changes} from {peer}"),
    }
}

/// The path a change is about, and whether it is a folder.
pub fn path_of(c: &Change) -> (&str, bool) {
    (c.rel(), c.is_dir())
}

/// Sorts every change into its list. Each line keeps its folder and path,
/// and its text leaves the folder's name out: patterns see paths that way.
pub fn group(p: &Preview, peer: &str) -> Groups {
    let mut g = Groups::default();
    let newer_where = match p.request.direction {
        Direction::Push => format!("newer on {peer}"),
        Direction::Pull => "newer on this computer".to_string(),
    };
    for (folder, f) in p.folders.iter().enumerate() {
        let line = |rel: &str, is_dir: bool, text: String, copies: Option<Copies>| Line {
            folder,
            rel: rel.to_string(),
            is_dir,
            text,
            ignorable: true,
            copies,
            tick_rel: Some(rel.to_string()),
            tick: tick_of(f, rel),
        };
        // (list, root) -> files and folders, so noise folders become one
        // line per list.
        let mut noise: Vec<(u8, &str, [u64; 2])> = Vec::new();
        let mut bump = |list: u8, root: &'static str, is_dir: bool| {
            let known = noise
                .iter()
                .position(|(l, r, _)| *l == list && *r == root)
                .unwrap_or(noise.len());
            if known == noise.len() {
                noise.push((list, root, [0; 2]));
            }
            noise[known].2[usize::from(is_dir)] += 1;
        };
        for c in &f.plan.changes {
            let list = match c {
                Change::Add(_) => 0,
                Change::Update { .. } | Change::Replace { .. } => 1,
                Change::TimestampOnly(_) => 2,
                Change::RemoveFile(_) | Change::RemoveDir { .. } => 3,
            };
            let (rel, is_dir) = path_of(c);
            if let Some(root) = lump(rel) {
                bump(list, root, is_dir);
                continue;
            }
            let newer = f.newer.contains(rel);
            // The file it is written over, under another spelling there.
            let old = f.over.get(rel);
            let text = match c {
                Change::Replace { .. } if newer => {
                    format!("{rel} (replaces a different kind of entry, {newer_where})")
                }
                Change::Replace { .. } => format!("{rel} (replaces a different kind of entry)"),
                Change::RemoveDir { files, ignored, .. } => {
                    let total = files + ignored;
                    let ignored = match ignored {
                        0 => String::new(),
                        n => format!(", {n} of them ignored"),
                    };
                    let newer = if newer {
                        format!(", some {newer_where}")
                    } else {
                        String::new()
                    };
                    format!(
                        "Remove folder {rel} ({}{ignored}{newer})",
                        plural(total, "file", "files")
                    )
                }
                _ => match (old.map(|old| beside(rel, old)), newer) {
                    (Some(old), true) => format!("{rel} (replaces {old}, {newer_where})"),
                    (Some(old), false) => format!("{rel} (replaces {old})"),
                    (None, true) => format!("{rel} ({newer_where})"),
                    (None, false) => rel.to_string(),
                },
            };
            let copies = match old {
                Some(_) => Some(Copies::Both),
                None => Copies::of(c, p.request.direction),
            };
            g.list(list).push(line(rel, is_dir, text, copies));
        }
        for (list, root, [files, folders]) in noise {
            let holds = match files {
                0 => plural(folders, "folder", "folders"),
                _ => plural(files, "file", "files"),
            };
            let text = format!("{root} contents ({holds})");
            g.list(list).push(line(root, true, text, None));
        }
        // Counted as removed files, so they are listed with the removals.
        for r in &f.replaced {
            let text = if r.was_folder {
                format!(
                    "Replace folder {} with {} ({})",
                    r.rel,
                    r.by,
                    plural(r.files, "file", "files")
                )
            } else {
                format!("Replace file {} with {}", r.rel, r.by)
            };
            // Its box is the box of what replaces it.
            let writer = f.writer_of(r);
            g.removed.push(Line {
                ignorable: false,
                tick_rel: writer.map(String::from),
                tick: writer.map_or(Tick::On, |w| tick_of(f, w)),
                ..line(&r.rel, r.was_folder, text, None)
            });
        }
    }
    g
}

/// `old` on the line of `rel`: its name alone where they are in one folder.
fn beside<'a>(rel: &str, old: &'a str) -> &'a str {
    if Apart::of(rel, old) == Apart::Accents {
        // On the screen it would be the same name again.
        return "one whose accents are stored another way";
    }
    match (rel.rsplit_once('/'), old.rsplit_once('/')) {
        (Some((folder, _)), Some((its, name))) if folder == its => name,
        _ => old,
    }
}

/// Names the transfer skips, each with its reason: those the destination
/// cannot hold, then those it leaves in place there.
pub fn skipped(p: &Preview) -> Vec<String> {
    p.folders
        .iter()
        .flat_map(|f| f.skipped.iter().chain(&f.left_in_place))
        .map(|(rel, why)| {
            let why = why.replace('`', "");
            if why.contains(rel.as_str()) {
                why
            } else {
                format!("{rel}: {why}")
            }
        })
        .collect()
}

impl Groups {
    fn list(&mut self, n: u8) -> &mut Vec<Line> {
        match n {
            0 => &mut self.added,
            1 => &mut self.changed,
            2 => &mut self.timestamp_only,
            _ => &mut self.removed,
        }
    }
}

/// Warnings for the top of the preview, most serious first.
pub fn warnings(p: &Preview, peer: &str) -> Vec<String> {
    let mut w = super::preview_notes::newer(p, peer);
    w.extend(super::preview_notes::written_over(p, peer));
    w.extend(
        p.folders
            .iter()
            .flat_map(|f| f.replaced.iter().filter(|r| !f.keeps(r)))
            .map(|r| r.warning()),
    );
    w.extend(p.warnings.iter().cloned());
    // Each skipped name is listed under Skipped; the top only says how many
    // won't arrive. Nothing happens to a name left in place.
    let n: u64 = p.folders.iter().map(|f| f.skipped.len() as u64).sum();
    if n > 0 {
        let dest = match p.request.direction {
            Direction::Push => peer.to_string(),
            Direction::Pull => "this computer".to_string(),
        };
        w.push(format!(
            "{} can't be copied to {dest} and will be skipped.",
            plural(n, "file", "files")
        ));
    }
    w
}

#[cfg(test)]
#[path = "preview_spelling_tests.rs"]
mod spelling_tests;
#[cfg(test)]
#[path = "preview_tests.rs"]
mod tests;
