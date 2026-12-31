//! What a transfer will do, and the pure checks that shape it.

use super::clashes::Apart;
use super::sync_count::SyncChoice;
use crate::manifest::{Change, Kind, Plan};
use crate::model::{Direction, FolderId, InstanceId, ProjectId};
use crate::plain::fold;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct TransferRequest {
    pub peer: InstanceId,
    pub project: ProjectId,
    pub direction: Direction,
    pub send_everything: bool,
    /// Only the lines its user ticks go, and none is at first: files alone,
    /// with no commands, and the description only where they chose it too.
    pub only_chosen: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub request: TransferRequest,
    pub folders: Vec<FolderPreview>,
    /// Folders of the project this transfer skips, so the sheet can still
    /// name every folder and say why.
    pub left_out: Vec<LeftOut>,
    pub warnings: Vec<String>,
    /// The other computer's ids this computer's project takes on when the
    /// transfer runs; `request.project` is already the new id.
    pub link: Option<super::link::Link>,
    /// The transfer changes the description on the receiving computer.
    pub description: bool,
    /// It would, and leaves it as it is, as only what was chosen goes.
    pub description_left: bool,
    /// Why a sync chose this direction; None for a push or pull asked for
    /// as such.
    pub sync: Option<SyncChoice>,
    /// A transfer allowed only by a built-in file command skips command
    /// exchange. A scoped push writes only to existing project folders.
    pub files_only: bool,
    /// Nobody looks this over before it runs (`unattended`), so where the
    /// other computer keeps a folder places none here.
    pub unseen: bool,
    /// It is between folders that both computers have in place, and changes
    /// nothing of the project besides its files: no folder of it, no name and
    /// no description.
    pub in_place: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LeftOut {
    pub name: String,
    /// A full sentence: what is wrong and what to do.
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FolderPreview {
    pub folder: FolderId,
    pub name: String,
    pub source_path: String,
    pub dest_path: String,
    pub dest_will_be_created: bool,
    /// The destination was there already, with files in it, and not yet
    /// this project's folder: the transfer makes it that.
    pub unclaimed: bool,
    /// The computer written to has this folder as the project's already.
    /// Running is what records a new one there, also with nothing to copy.
    pub dest_set_up: bool,
    /// The files come from a disk that keeps no executable bit, so each goes
    /// with the one that the copy it replaces has.
    pub no_exec: bool,
    pub plan: Plan,
    /// (rel, reason) for names the destination cannot hold.
    pub skipped: Vec<(String, String)>,
    /// (rel, reason) for destination names left in place rather than
    /// removed, such as those a copy on Windows can't hold.
    pub left_in_place: Vec<(String, String)>,
    /// Destination entries that writing the source removes without a
    /// removal line of their own, such as a folder replaced by a file.
    pub replaced: Vec<Replaced>,
    /// Temp files an unfinished transfer left in this computer's copy, for
    /// a pull to clear before it writes. Empty for a push, whose receiver
    /// clears its own.
    pub leftovers: Vec<std::path::PathBuf>,
    /// What both computers hold once this folder is transferred, unless a
    /// file fails, for the next sync to compare with: see `baseline`. Shared,
    /// as the window copies the preview every frame and this grows with
    /// the folder.
    pub baseline: Arc<[u64]>,
    /// Paths this transfer leaves as they are, with everything under them:
    /// the lines unticked in the preview. Starts as `newer`.
    pub unticked: BTreeSet<String>,
    /// Paths whose change would overwrite or remove what the receiving
    /// computer changed since the last transfer, or has newer: see `newer`.
    pub newer: BTreeSet<String>,
    /// Paths that start unticked although the list they were started from
    /// had them ticked, or all of the project was to go: the receiving
    /// computer changed them too by now (`Seen::tick`).
    pub held: BTreeSet<String>,
    /// Paths whose change would overwrite or remove a file or link on the
    /// receiving computer that no record shows as left there by the last
    /// transfer, so that the other computer may never have had it: see
    /// `newer`. A transfer nobody looks over names these in its answer
    /// (`unattended`). Shared, as it grows with the folder.
    pub unproven: Arc<BTreeSet<String>>,
    /// The added files and links that both computers held as they are here:
    /// the receiving one has them no more, so its user, or another transfer,
    /// removed them there. A chain's step doesn't bring them back unless it
    /// may undo what was changed there. Shared, as `unproven` is.
    pub brings_back: Arc<BTreeSet<String>>,
    /// The files that the receiving computer made programs since, or no
    /// programs any more. They stay that when their content goes: only a line
    /// that is `newer` too and gets ticked takes all of a file. Shared, as
    /// `unproven` is.
    pub own_bit: Arc<BTreeSet<String>>,
    /// The added files that take the place of one the receiving computer
    /// has under another spelling, as its disk holds one of the two names:
    /// each by its path, with that of the file it replaces. Shared, as the
    /// window copies the preview every frame.
    pub over: Arc<BTreeMap<String, String>>,
    /// The new names that a file, link or folder there only gets once the
    /// transfer says that the old one goes: see `respelled::Renamed`.
    pub renamed: Arc<BTreeMap<String, String>>,
    /// Each file a change touches, on either computer, as both held it
    /// after their last transfer: (path, fingerprint). A file left as it
    /// was keeps its fingerprint in the next baseline.
    pub before: Arc<[(String, u64)]>,
    /// Whether what changes there from the look on stays as it is, as for a
    /// chain's step: nobody looks that over, and it says that it goes over no
    /// change made there.
    pub bound: super::Bound,
    /// What the ignore list kept out of the sending computer's copy.
    pub ignored: Ignored,
}

/// What an ignore list left out of a scan. None of it is compared, so
/// none of it shows as a change: the folders it didn't look into, and how
/// many files besides, which a scan counts and doesn't name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ignored {
    /// Shared, as the window copies the preview every frame.
    pub dirs: Arc<[String]>,
    pub evidence: Arc<crate::ignore_rules::explain::Evidence>,
    pub files: u64,
}

impl Preview {
    /// A name match takes the peer's id only after confirmation.
    pub fn local_id(&self) -> ProjectId {
        self.link.as_ref().map_or(self.request.project, |l| l.from)
    }
}

impl FolderPreview {
    /// Whether the computer written to has it already, as the project's.
    pub fn is_there(&self) -> bool {
        self.dest_set_up && !self.dest_will_be_created
    }

    /// Whether this transfer leaves `rel` as it is: its line, or the line
    /// of a folder above it, is unticked.
    pub fn is_unticked(&self, rel: &str) -> bool {
        !self.unticked.is_empty() && under_any(rel, |p| self.unticked.contains(p))
    }

    /// The changes this transfer makes.
    pub fn chosen(&self) -> impl Iterator<Item = &Change> {
        self.plan
            .changes
            .iter()
            .filter(|c| !self.is_unticked(c.rel()))
    }

    /// The path of the change that writes what takes `r`'s place: the same
    /// path, or one that the disk there takes for it, which differs by case
    /// alone wherever that will do.
    pub fn writer_of(&self, r: &Replaced) -> Option<&str> {
        let writes = |c: &&Change| matches!(c, Change::Add(_) | Change::Replace { .. });
        let writers = self.plan.changes.iter().filter(writes).map(Change::rel);
        let recased = |w: &&str| Apart::of(w, &r.rel) == Apart::Case;
        let same = fold(&r.rel);
        let exact = writers.clone().find(|w| *w == r.rel);
        let exact = exact.or_else(|| writers.clone().find(recased));
        exact.or_else(|| writers.clone().find(|w| fold(w) == same))
    }

    /// Whether this transfer leaves `r` as it is, as the line of what
    /// would take its place is unticked.
    pub fn keeps(&self, r: &Replaced) -> bool {
        self.writer_of(r).is_some_and(|w| self.is_unticked(w))
    }
}

/// Whether `rel` or a folder above it is one `hit` picks.
pub(crate) fn under_any(rel: &str, hit: impl Fn(&str) -> bool) -> bool {
    hit(rel) || rel.match_indices('/').any(|(i, _)| hit(&rel[..i]))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Replaced {
    pub rel: String,
    /// Files removed, ignored ones included.
    pub files: u64,
    pub ignored: u64,
    /// What takes its place: "a file", "a link" or "a folder".
    pub by: String,
    /// False when a single file is replaced by a folder.
    pub was_folder: bool,
}

impl Replaced {
    pub fn warning(&self) -> String {
        if !self.was_folder {
            return format!("Replacing file `{}` with {}.", self.rel, self.by);
        }
        let files = match self.files {
            1 => "1 file".to_string(),
            n => format!("{n} files"),
        };
        let ignored = match self.ignored {
            0 => String::new(),
            n => format!(" ({n} of them ignored)"),
        };
        format!(
            "Replacing folder `{}` with {} removes {files} inside it{ignored}.",
            self.rel, self.by
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// New files. A new folder is none of them.
    pub added: u64,
    pub changed: u64,
    pub timestamp_only: u64,
    /// Files that will be deleted, including those inside removed folders.
    pub removed_files: u64,
    /// Changes this transfer makes although what they replace or remove
    /// is newer on the receiving computer (`FolderPreview::newer`).
    pub dest_newer: u64,
    /// Files the transfer leaves as they are, as the line about them is
    /// unticked; an unticked folder counts the files inside it.
    pub unticked: u64,
    /// Folders the transfer makes, and empty ones it removes, which the
    /// files don't tell of.
    pub folders: u64,
}

impl Preview {
    /// What the transfer does, file by file, apart from unticked lines.
    pub fn counts(&self) -> Counts {
        self.tally(true)
    }

    /// What it would do with every line ticked.
    pub fn counts_all_ticked(&self) -> Counts {
        self.tally(false)
    }

    fn tally(&self, with_ticks: bool) -> Counts {
        let mut c = Counts::default();
        for f in &self.folders {
            for change in &f.plan.changes {
                let files = match change {
                    Change::RemoveDir { files, ignored, .. } => files + ignored,
                    Change::Add(e) if e.kind == Kind::Dir => 0,
                    _ => 1,
                };
                if with_ticks && f.is_unticked(change.rel()) {
                    c.unticked += files;
                    continue;
                }
                match change {
                    Change::Add(_) => c.added += files,
                    Change::Update { .. } | Change::Replace { .. } => c.changed += 1,
                    Change::TimestampOnly(_) => c.timestamp_only += 1,
                    Change::RemoveFile(_) | Change::RemoveDir { .. } => c.removed_files += files,
                }
                c.folders += u64::from(files == 0);
                c.dest_newer += u64::from(f.newer.contains(change.rel()));
            }
            for r in &f.replaced {
                if with_ticks && f.keeps(r) {
                    c.unticked += r.files;
                } else {
                    c.removed_files += r.files;
                }
            }
        }
        c
    }

    /// Nothing at all to do: no file changes, and the description matches.
    pub fn is_empty(&self) -> bool {
        self.files_match() && !self.description
    }

    /// Whether the commands stay as they are on both computers.
    pub fn no_commands(&self) -> bool {
        self.files_only || self.request.only_chosen
    }

    /// Whether what it sends says nothing of the description.
    pub fn no_description(&self) -> bool {
        self.no_commands() && !self.description
    }

    /// Takes the description along with the chosen files, where it differs.
    pub fn choose_description(&mut self) {
        self.description |= std::mem::take(&mut self.description_left);
    }

    /// The folder a push begins although nothing in it goes: the
    /// description only travels with the start of a folder.
    pub fn description_folder(&self) -> Option<FolderId> {
        let bare = |f: &FolderPreview| f.chosen().next().is_none();
        let alone = self.description && self.folders.iter().all(bare);
        let mut there = self.folders.iter().filter(|f| f.is_there());
        there.next().filter(|_| alone).map(|f| f.folder)
    }

    pub fn files_match(&self) -> bool {
        self.folders.iter().all(|f| f.plan.changes.is_empty())
    }

    /// Whether running it changes anything: a ticked change, or the
    /// description.
    pub fn does_something(&self) -> bool {
        self.description || self.folders.iter().any(|f| f.chosen().next().is_some())
    }

    /// Files differ, but every change is unticked.
    pub fn all_unticked(&self) -> bool {
        !self.files_match() && self.folders.iter().all(|f| f.chosen().next().is_none())
    }
}

#[cfg(test)]
#[path = "preview_tests.rs"]
pub(super) mod tests;
