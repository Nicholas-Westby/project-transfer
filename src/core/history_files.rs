//! The files that went with a run, as the history has them: their names,
//! and of the first few what shows of them (`history_previews`).

use super::chain_run::ChainRun;
use super::history_previews::Unread;
use super::remote_calls::RemoteAsk;
use crate::chain::key;
use crate::protocol::SentFile;
use crate::run_files::{Preview, RunFolder};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// How many files of a run have a preview.
pub const PREVIEWS: usize = 12;

/// A file that went with a run. No `Debug`, which could end up in the log.
#[derive(Clone)]
pub struct PastFile {
    /// The input it was for, called as the run's other inputs are.
    pub input: String,
    pub name: String,
    pub size: Option<u64>,
    pub(super) slot: Slot,
}

/// What the history has of what is in a file.
#[derive(Clone, Default)]
pub enum Kept {
    /// Its preview is being made.
    #[default]
    Soon,
    Preview(Arc<Preview>),
    /// No more than its name.
    Nothing,
    /// Its preview made room for those of newer runs.
    Dropped,
}

/// Shared by every run that had the file: a chain, and each time a step of
/// it ran.
#[derive(Clone, Default)]
pub(super) struct Slot(Arc<Mutex<Kept>>);

impl Slot {
    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn set(&self, kept: Kept) {
        *self.lock() = kept;
    }
}

impl PastFile {
    fn new(input: String, name: &str, size: Option<u64>) -> PastFile {
        PastFile {
            input,
            name: name.into(),
            size,
            slot: Slot::default(),
        }
    }

    /// One of which `kept` is all there will be.
    pub fn with(input: &str, name: &str, size: u64, kept: Kept) -> PastFile {
        let file = PastFile::new(input.into(), name, Some(size));
        file.slot.set(kept);
        file
    }

    pub fn kept(&self) -> Kept {
        self.slot.lock().clone()
    }

    /// The memory its preview takes, and which one that is: runs share some.
    pub(super) fn takes(&self) -> Option<(usize, *const Mutex<Kept>)> {
        match &*self.slot.lock() {
            Kept::Preview(p) => Some((p.bytes(), Arc::as_ptr(&self.slot.0))),
            _ => None,
        }
    }

    pub(super) fn drop_preview(&self) {
        self.slot.set(Kept::Dropped);
    }
}

/// What its user looked at of the files another computer sent, by where the
/// copies are.
pub(super) type Seen = Vec<Saw>;
type Saw = (PathBuf, Arc<Preview>);

/// Each as small as the history keeps it. What a sheet shows is much to
/// hold on to for a run that may wait for an earlier one of its command.
pub(super) async fn smaller(seen: Seen) -> Seen {
    if seen.is_empty() {
        return seen;
    }
    let each = |(path, shown): Saw| (path, Arc::new(shown.for_history()));
    let work = move || seen.into_iter().map(each).collect();
    tokio::task::spawn_blocking(work).await.unwrap_or_default()
}

/// The files of a run that is about to start.
#[derive(Default)]
pub(super) struct Files {
    pub(super) listed: Vec<PastFile>,
    pub(super) unread: Vec<Unread>,
}

impl Files {
    /// Those its user chose for a command here, whose copies are in
    /// `folder`.
    pub(super) fn chosen(folder: &RunFolder, chosen: &[(String, Vec<PathBuf>)]) -> Files {
        let mut files = Files::default();
        for (sent, at) in folder.copies() {
            let mine = chosen.iter().filter(|(var, _)| *var == sent.var);
            let named = |path: &&PathBuf| path.file_name().is_some_and(|n| *n == *sent.name);
            let own = mine.flat_map(|(_, all)| all).find(named).cloned();
            let file = PastFile::new(sent.var.clone(), &sent.name, Some(sent.size));
            files.add(file, at, own, None);
        }
        files
    }

    /// Those another computer sent.
    pub(super) fn sent(folder: Option<&RunFolder>, seen: &[Saw]) -> Files {
        let mut files = Files::default();
        for (sent, at) in folder.into_iter().flat_map(RunFolder::copies) {
            let file = PastFile::new(sent.var.clone(), &sent.name, Some(sent.size));
            let seen = seen_of(seen, &at);
            files.add(file, at, None, seen);
        }
        files
    }

    /// Those that go to another computer.
    pub(super) fn asked(ask: &RemoteAsk) -> Files {
        let mut files = Files::default();
        for local in &ask.files {
            let file = PastFile::new(local.var.clone(), &local.name, Some(local.size));
            files.add(file, local.path.clone(), Some(local.path.clone()), None);
        }
        files
    }

    /// Those of every step of a chain that takes them. What its user saw of
    /// them is let go of: it is much for a run that can take hours.
    pub(super) fn of_chain(run: &mut ChainRun) -> Files {
        let mut files = Files::default();
        let sent = run.asker.as_mut().map(|who| std::mem::take(&mut who.seen));
        for ((n, step), args) in run.steps.numbered().into_iter().zip(&run.args) {
            let inputs = crate::command_inputs::inputs(&step.command.command.line);
            let taken = |var: &str| inputs.iter().any(|i| i.var == var);
            for (var, paths) in args.files.iter().filter(|(var, _)| taken(var)) {
                for path in paths {
                    let Some(name) = path.file_name() else {
                        continue;
                    };
                    let file = PastFile::new(key(&n, var), &name.to_string_lossy(), None);
                    let seen = sent.as_ref().and_then(|seen| seen_of(seen, path));
                    let own = sent.is_none().then(|| path.clone());
                    files.add(file, path.clone(), own, seen);
                }
            }
        }
        files
    }

    fn add(
        &mut self,
        file: PastFile,
        at: PathBuf,
        own: Option<PathBuf>,
        seen: Option<Arc<Preview>>,
    ) {
        if self.unread.len() < PREVIEWS {
            self.unread.push(Unread {
                slot: file.slot.clone(),
                at,
                own,
                seen,
            });
        } else {
            file.slot.set(Kept::Nothing);
        }
        self.listed.push(file);
    }
}

/// The files of the step called `number`, whose copies are in `folder`.
/// What the chain has of them is not read again each time it runs.
pub(super) fn of_step(run: &ChainRun, number: &str, folder: &RunFolder) -> Vec<PastFile> {
    let of = |f: &SentFile| {
        let input = key(number, &f.var);
        let same = |c: &&PastFile| c.input == input && c.name == f.name;
        let mut file = PastFile::new(f.var.clone(), &f.name, Some(f.size));
        match run.files.iter().find(same) {
            Some(known) => file.slot = known.slot.clone(),
            None => file.slot.set(Kept::Nothing),
        }
        file
    };
    folder.files().iter().map(of).collect()
}

fn seen_of(seen: &[Saw], at: &Path) -> Option<Arc<Preview>> {
    let found = seen.iter().find(|(path, _)| path == at);
    found.map(|(_, preview)| preview.clone())
}

#[cfg(test)]
#[path = "history_files_tests.rs"]
mod tests;
