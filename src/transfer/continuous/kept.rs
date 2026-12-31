//! What the passes of a project to or from one computer go by besides the
//! two copies. What both held is on record on the disk, as after any transfer
//! (`transfer::records`), and each look brings that up to date (`settle`).
//! The rest is worth keeping only while the app runs.

use super::super::AsScanned;
use super::super::baseline::{Baseline, fingerprint, of_own_times, print_of, prints_of, twice};
use super::super::check::{Known, stamp};
use super::super::recorded::Held;
use super::super::records::OnRecord;
use super::broke::{Asked, Late};
use super::gone::Gone;
use crate::manifest::{Entry, Kind, Manifest, Reads};
use crate::model::{Baselines, Direction, FolderId, InstanceId};
use crate::recovery::Spare;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use uuid::Uuid;

mod copies;

pub(in crate::transfer) use copies::Copies;
use copies::{Which, gone};

type Dirs = HashMap<FolderId, Arc<HashSet<u64>>>;

#[derive(Default)]
pub struct Kept {
    /// What a pass had under way as it broke off, for the look after it.
    maybe: HashMap<FolderId, Asked>,
    /// What came of that, until a pass that comes to its end tells of it.
    late: Vec<Late>,
    /// So that no file is hashed twice.
    pub(super) known: Known,
    /// The project's folders' own ones that both had, which no record tells
    /// of. By it an empty one was removed on the sending computer, or just
    /// made on the other.
    dirs: Dirs,
    /// Folders that the last look found whole on the sending computer. Another
    /// one in the place of one never was.
    whole: HashMap<FolderId, Which>,
}

/// What a look for a pass goes by besides the two copies.
#[derive(Clone, Copy)]
pub(in crate::transfer) struct OfPass<'a> {
    pub(in crate::transfer) kept: &'a Kept,
    pub(in crate::transfer) direction: Direction,
    /// None for an older version there, which doesn't know what a pass is.
    pub(in crate::transfer) id: Option<Uuid>,
    /// For a pull.
    pub(in crate::transfer) spare: &'a Spare,
    pub(in crate::transfer) reads: Reads,
}

/// What a look makes of the record, for the preview that follows it.
#[derive(Default)]
pub(in crate::transfer) struct Record {
    pub(in crate::transfer) id: Option<Uuid>,
    pub(in crate::transfer) reads: Reads,
    /// What both hold, of each folder where anything tells.
    held: Held,
    /// Whether that isn't on record yet.
    news: bool,
    /// What came of a pass before it which broke off.
    late: Vec<Late>,
    /// Folders whose files are gone from one of the two. A drive that isn't
    /// there reads like that too, so a pass takes nothing away by it and
    /// brings nothing to it.
    pub(in crate::transfer) gone: HashMap<FolderId, Gone>,
    whole: HashMap<FolderId, Which>,
    /// Folders where nothing tells what of a pass before it arrived.
    unseen: HashSet<FolderId>,
    /// Folders that aren't where this computer has them.
    pub(in crate::transfer) away: HashSet<FolderId>,
    dirs: Dirs,
    /// Whether there is anything to preview.
    pub(in crate::transfer) differs: bool,
    /// For a pull: the folders here as the look found them.
    pub(in crate::transfer) scanned: HashMap<FolderId, Arc<AsScanned>>,
}

impl Record {
    /// What both hold, for the preview that follows the look.
    pub(in crate::transfer) fn settled(&self, peer: InstanceId) -> Baselines {
        Baselines {
            folders: self.held.folders.clone(),
            ..Baselines::none(peer)
        }
    }

    /// Whether both computers had the folder `rel` in `folder`.
    pub(in crate::transfer) fn had(&self, folder: FolderId, rel: &str) -> bool {
        let dirs = self.dirs.get(&folder);
        dirs.is_some_and(|d| d.contains(&dir_print(rel)))
    }

    /// Whether anything tells which computer changed what in `folder`.
    pub(super) fn knows(&self, folder: FolderId) -> bool {
        self.held.folders.contains_key(&folder)
    }

    /// What has to go on record.
    pub(super) fn news(&self) -> Option<Held> {
        self.news.then(|| self.held())
    }

    pub(super) fn held(&self) -> Held {
        self.held.clone()
    }
}

impl OfPass<'_> {
    pub(in crate::transfer) fn record(&self) -> Record {
        Record {
            id: self.id,
            reads: self.reads,
            ..Default::default()
        }
    }

    /// Takes in the scan of `folder` here, at `root`.
    pub(in crate::transfer) fn scanned_here(
        &self,
        record: Option<&mut Record>,
        folder: FolderId,
        root: &Path,
        m: &mut Manifest,
    ) {
        if let (Some(r), Direction::Pull) = (record, self.direction) {
            let found = Arc::new(AsScanned::of(root.to_owned(), m));
            r.scanned.insert(folder, found);
            self.spare.times_as_sent(root, m);
        }
    }
}

impl Kept {
    /// What both held of `folder` as it is on record, brought up to date
    /// with what the look shows, and noted in `record` too. Two copies that
    /// are alike tell all of it, also where nothing is on record.
    pub(in crate::transfer) fn settle(
        &self,
        folder: FolderId,
        OnRecord { both, own }: OnRecord,
        copies: &Copies,
        record: &mut Record,
    ) -> Option<Baseline> {
        record.differs |= copies.differ;
        let alike = copies.here.is_some() && copies.there.is_some() && !copies.differ;
        let on_record = both.is_some();
        let both = both.or_else(|| alike.then(Baseline::default))?;
        // A look at each file itself takes nothing for granted: it is the
        // first one, or the one before it broke off.
        let before = match record.reads {
            Reads::Files => None,
            Reads::Lists => self.whole.get(&folder),
        };
        let first = before.is_none_or(|which| *which != copies.which());
        let gone = gone(copies, &both, first);
        let left_out = gone.is_some() || copies.here.is_none() || copies.there.is_none();
        let dirs = self.dirs.get(&folder).cloned().unwrap_or_default();
        let (mut now, mut now_dirs) = (HashSet::new(), HashSet::new());
        if left_out {
            // What the one held shows again once its drive is back.
            now.extend(both.all());
            now_dirs.extend(dirs.iter());
        } else {
            record.whole.insert(folder, copies.which());
        }
        record.gone.extend(gone.map(|gone| (folder, gone)));
        // Alike on both, whoever brought it there, or as it was held on one.
        // What neither has any more tells of nothing: a file that comes back
        // as it once was is a change of its own.
        let (here, there) = copies.prints(prints_of);
        now.extend(here.intersection(&there));
        now.extend(both.of(&here).chain(both.of(&there)));
        let (here, there) = copies.prints(|e| (e.kind == Kind::Dir).then(|| dir_print(&e.rel)));
        now_dirs.extend(here.intersection(&there));
        now_dirs.extend(
            dirs.iter()
                .filter(|d| here.contains(d) || there.contains(d)),
        );
        record.dirs.insert(folder, Arc::new(now_dirs));
        let (_, to) = copies.ends();
        let to = to.filter(|_| gone != Some(Gone::There));
        if to.is_none() {
            record.unseen.insert(folder);
        }
        if let (Some(maybe), Some(to)) = (self.maybe.get(&folder), to) {
            for e in maybe.came(to) {
                // Whether it is a program there can be its user's doing.
                now.extend(print_of(e));
                record.late.push(Late {
                    folder,
                    rel: e.rel.clone(),
                    gone: None,
                    done: true,
                });
            }
            record.late.extend(maybe.went(folder, to));
        }
        // Both have this content now, each under its own time. A change of
        // either is then known to be of that one alone.
        for m in copies.here.iter().chain(&copies.there) {
            let print = |rel: &String| {
                let (size, at) = stamp(rel, m)?;
                Some(fingerprint(rel, size, at))
            };
            now.extend(copies.same.iter().filter_map(print));
        }
        now.extend(copies.same.iter().map(|rel| twice(rel)));
        let held = |e: &Entry| print_of(e).is_some_and(|print| now.contains(&print));
        let by_own = to.map(|to| of_own_times(to, held));
        now.extend(by_own.into_iter().flatten());
        let now: Baseline = now.into_iter().collect();
        if let Some(own) = own.filter(|_| left_out) {
            // What was under way is settled once its files are to be seen.
            record.held.take(folder, own);
            return Some(now);
        }
        // Then it is for good. Asked again later, the same record would take
        // what a user did since, such as putting a file back, for the pass's.
        let open = own.is_none_or(|own| own.underway.contains_key(&folder));
        record.news |= open || !on_record || now != both;
        let Held {
            folders, places, ..
        } = &mut record.held;
        folders.insert(folder, now.all().collect());
        places.insert(folder, copies.places.clone());
        Some(now)
    }

    /// Takes in what a look found.
    pub(super) fn learned(&mut self, record: &Record) {
        self.late.extend(record.late.iter().cloned());
        self.maybe.retain(|id, _| record.unseen.contains(id));
        self.whole.clone_from(&record.whole);
        self.dirs.clone_from(&record.dirs);
    }

    /// How many files of passes that broke off are known to have arrived.
    pub(super) fn came_late(&self) -> u64 {
        self.late.iter().filter(|l| l.came()).count() as u64
    }

    /// What came of passes that broke off, told once.
    pub(super) fn late(&mut self) -> Vec<Late> {
        std::mem::take(&mut self.late)
    }

    /// A pass broke off with this done or under way.
    pub(super) fn broke_off(&mut self, asked: HashMap<FolderId, Asked>) {
        self.maybe = asked;
    }

    /// All of it is over, which told how far its last pass came. The next
    /// one tells of what goes by itself.
    pub fn over(&mut self) {
        self.maybe.clear();
        self.late.clear();
    }
}

/// A folder as a number, by its path alone.
fn dir_print(rel: &str) -> u64 {
    fingerprint(rel, 0, 0)
}
