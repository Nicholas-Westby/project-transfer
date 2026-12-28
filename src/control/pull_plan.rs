//! What a pull for a program set out to do, kept for its answer, and what
//! of that a finished pull did: a file that could not be written or
//! removed is still as it was, and no list says otherwise. A folder that
//! could not be removed may be gone in part, and is told as that.

use crate::manifest::{Change, Kind};
use crate::transfer::{Failed, FolderPreview, LeftOut, OnlyHere, Preview, Summary, taken};

/// A path in one of the project's folders that a pull takes away.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gone {
    /// The folder's name.
    pub folder: String,
    pub rel: String,
    pub is_dir: bool,
    /// How many files go with a folder, in words, after a space.
    pub holding: String,
    /// The path of the plan's line that takes it, which is another one
    /// where a name of another kind and case is written over it: a
    /// failure is told by that path.
    pub line: String,
}

impl Gone {
    /// As a list names it: the folder's name, the path, and a slash and
    /// its files for a folder.
    pub fn named(&self) -> String {
        let slash = if self.is_dir { "/" } else { "" };
        format!("{}/{}{slash}{}", self.folder, self.rel, self.holding)
    }
}

/// What a pull set out to do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Planned {
    /// Each folder it pulls, by name, and where that is on this computer.
    pub folders: Vec<(String, String)>,
    /// The lines that replace or remove something although nothing shows
    /// that the other computer ever had this computer's copy
    /// (`transfer::unattended`).
    pub only_here: Vec<OnlyHere>,
    pub left_out: Vec<LeftOut>,
    /// Folders of the other computer's that this computer's ignore list
    /// left out, each as its folder's name, a slash and its path there.
    pub ignored: Vec<String>,
    /// How many files that list left out besides.
    pub ignored_files: u64,
    /// What this computer's disk can't hold under its name, and so never
    /// gets: the path as for `ignored`, and why.
    pub skipped: Vec<(String, String)>,
    /// What it removes here, as the other computer doesn't have it.
    pub removes: Vec<Gone>,
    /// What goes from here as something of another kind takes its name,
    /// such as a folder where the other computer has a file, each with
    /// what takes its place.
    pub replaces: Vec<(Gone, String)>,
    /// Names here that the other computer doesn't have and that stay all
    /// the same, each with why: the path as for `ignored`.
    pub left_in_place: Vec<(String, String)>,
    /// The project was matched by name with one this computer had already.
    pub matched: bool,
    /// The other computer's description was the later edit, and is this
    /// computer's now.
    pub description: bool,
    /// Folders, each with its place, that were on this computer with
    /// files in them and not yet the project's.
    pub claimed: Vec<(String, String)>,
    /// Whether any file or folder differed, one of the project's folders
    /// that wasn't on this computer's disk and is made included: without
    /// that, at most the description comes.
    pub differs: bool,
    /// The project wasn't on this computer, under its id or matched by
    /// its name: the pull makes it.
    pub new_project: bool,
    /// Of the paths a program asked for alone, those that bring no change.
    /// None for a transfer of the whole project.
    pub idle: Option<Vec<String>>,
}

/// What a finished pull did with what it had set out to take from this
/// computer. An answer's lists and counts all come from this one look at
/// what failed.
pub struct Took<'a> {
    /// What it removed, each with what took its place if something did.
    pub removed: Vec<(&'a Gone, Option<&'a str>)>,
    /// The folders this computer could not remove whole, told the same
    /// way: removing one goes file by file, so some of what was in it
    /// may be gone.
    pub in_part: Vec<(&'a Gone, Option<&'a str>)>,
    /// What it replaced or removed, in whole or in part, that only this
    /// computer had.
    pub only_here: Vec<OnlyHere>,
    /// Where each line that failed did.
    pub failed: Failed<'a>,
}

impl Planned {
    /// `was_here`: the project was on this computer before this pull.
    pub fn of(p: &Preview, only_here: Vec<OnlyHere>, was_here: bool) -> Planned {
        let placed = |f: &FolderPreview| (f.name.clone(), f.dest_path.clone());
        // One that no chosen file goes to is left alone.
        let some = |f: &&FolderPreview| f.chosen().next().is_some();
        let goes = |f: &&FolderPreview| !p.request.only_chosen || some(f);
        let ignored = p.folders.iter().flat_map(|f| {
            let within = |dir: &String| format!("{}/{dir}", f.name);
            f.ignored.dirs.iter().map(within)
        });
        let within = |f: &FolderPreview, (rel, why): &(String, String)| {
            (format!("{}/{rel}", f.name), why.clone())
        };
        let skipped = p.folders.iter().flat_map(|f| {
            let all = f.skipped.iter();
            all.map(move |s| within(f, s))
        });
        let left_in_place = p.folders.iter().flat_map(|f| {
            let all = f.left_in_place.iter();
            all.map(move |s| within(f, s))
        });
        let gone = |f: &FolderPreview, rel: &str, is_dir: bool, holding: String| Gone {
            folder: f.name.clone(),
            rel: rel.to_string(),
            is_dir,
            holding,
            line: rel.to_string(),
        };
        let removes = p.folders.iter().flat_map(|f| {
            f.chosen().filter_map(move |c| match c {
                Change::RemoveFile(rel) => Some(gone(f, rel, false, String::new())),
                Change::RemoveDir {
                    rel,
                    files,
                    ignored,
                } => Some(gone(f, rel, true, held(files + ignored, *ignored))),
                _ => None,
            })
        });
        let replaces = p.folders.iter().flat_map(|f| {
            let all = f.replaced.iter().filter(|r| !f.keeps(r));
            all.map(move |r| {
                let holding = match r.was_folder {
                    true => held(r.files, r.ignored),
                    false => String::new(),
                };
                let line = f.writer_of(r).unwrap_or(&r.rel).to_string();
                let gone = gone(f, &r.rel, r.was_folder, holding);
                (Gone { line, ..gone }, r.by.clone())
            })
        });
        // A file or link goes for a folder too. A preview has no warning
        // for that, as nothing is inside one.
        let for_folders = p.folders.iter().flat_map(|f| {
            let known = |rel: &str| f.replaced.iter().any(|r| r.rel == rel);
            f.chosen().filter_map(move |c| match c {
                Change::Replace { entry } if entry.kind == Kind::Dir && !known(&entry.rel) => {
                    let gone = gone(f, &entry.rel, false, String::new());
                    Some((gone, "a folder".to_string()))
                }
                _ => None,
            })
        });
        Planned {
            folders: p.folders.iter().filter(goes).map(placed).collect(),
            only_here,
            left_out: p.left_out.clone(),
            ignored: ignored.collect(),
            ignored_files: p.folders.iter().map(|f| f.ignored.files).sum(),
            skipped: skipped.collect(),
            removes: removes.collect(),
            replaces: replaces.chain(for_folders).collect(),
            left_in_place: left_in_place.collect(),
            matched: p.link.is_some(),
            description: p.description,
            claimed: p
                .folders
                .iter()
                .filter(|f| f.unclaimed && goes(f))
                .map(placed)
                .collect(),
            differs: p
                .folders
                .iter()
                .any(|f| (f.dest_will_be_created && goes(&f)) || some(&f)),
            new_project: !was_here && p.link.is_none(),
            idle: None,
        }
    }

    /// Whether it has no folder to pull at all, each for a reason.
    pub(super) fn pulls_no_folder(&self) -> bool {
        self.idle.is_none() && self.folders.is_empty() && !self.left_out.is_empty()
    }

    /// What a pull that ended with `s` took. A line that failed is told
    /// as having left its path as it was: a file is written aside and
    /// renamed in, and the other computer refuses one before anything
    /// here is touched. Only a folder that was going when its line failed
    /// is told as one that may be gone in part.
    pub fn took<'a>(&'a self, s: &'a Summary) -> Took<'a> {
        let failed = Failed::of(&s.failures);
        let removes = self.removes.iter().map(|g| (g, None));
        let replaces = self.replaces.iter().map(|(g, by)| (g, Some(by.as_str())));
        let (mut removed, mut in_part) = (Vec::new(), Vec::new());
        for (gone, by) in removes.chain(replaces) {
            match failed.at(&gone.folder, &gone.line) {
                None => removed.push((gone, by)),
                Some(_) if failed.part_gone(&gone.folder, &gone.line) => in_part.push((gone, by)),
                Some(_) => {}
            }
        }
        Took {
            removed,
            in_part,
            only_here: taken(&self.only_here, &failed),
            failed,
        }
    }
}

/// How many files went with a folder, as a preview says it of one it
/// removes: those the ignore list leaves out go with their folder too.
fn held(files: u64, ignored: u64) -> String {
    let all = match files {
        1 => "1 file".to_string(),
        n => format!("{n} files"),
    };
    match ignored {
        0 => format!(" ({all})"),
        n => format!(" ({all}, {n} of them ignored)"),
    }
}

#[cfg(test)]
#[path = "pull_plan_tests.rs"]
mod tests;
