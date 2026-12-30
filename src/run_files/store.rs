//! The computer that runs a command keeps the files that came with the
//! run in a folder of the run's own, which goes once the command ends.

use super::names::read_by_programs;
use super::{FOLDER, FileInput, KEEP_FREE, MAX_WAITING, Named, Origin, Problem, rules, space};
use crate::code_page::ascii_for;
use crate::input_types::Files;
use crate::model::Os;
use crate::protocol::SentFile;
use crate::units;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// The longest path many programs on Windows take, without the character
/// that ends it in memory.
const MAX_PATH_WINDOWS: usize = 259;

/// Where runs' files go on this computer, and how much they take.
#[derive(Debug)]
pub struct Store {
    root: PathBuf,
    /// The bytes kept for runs whose folders are still there.
    waiting: Mutex<u64>,
}

impl Store {
    /// The folder for them in the data home `home`. What an earlier start
    /// left there goes: one copy of the app runs per data home, so no
    /// command of this one has it.
    pub fn open(home: &Path) -> Arc<Store> {
        let root = home.join(FOLDER);
        match fs::remove_dir_all(&root) {
            Ok(()) => tracing::info!("removed files that runs left at {}", root.display()),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => tracing::warn!("couldn't remove what runs left at {}: {e}", root.display()),
        }
        Arc::new(Store {
            root,
            waiting: Mutex::new(0),
        })
    }

    /// Room for the files `sent` for a run of a command with `inputs`:
    /// they are held to the rules for this computer, room is kept for
    /// them, and each input gets a folder, also one that takes no file.
    /// `me` names this computer to whoever sent them.
    pub fn room(
        self: &Arc<Self>,
        inputs: &[FileInput],
        sent: &[SentFile],
        me: &str,
        origin: Origin,
    ) -> Result<RunFolder, Vec<Problem>> {
        if let Some(p) = super::too_many(sent.len()) {
            return Err(vec![p]);
        }
        let named: Vec<Named> = sent
            .iter()
            .map(|f| Named {
                var: &f.var,
                name: &f.name,
                size: f.size,
                // A peer chose it, at any length.
                shown: format!("`{}`", super::cut(&f.name)),
            })
            .collect();
        let given = |var: &str| sent.iter().filter(|f| f.var == var).count();
        let mut found = rules(inputs, &named, given, Os::current(), origin);
        found.extend(read_by_programs(
            inputs,
            &named,
            Os::current(),
            origin,
            ascii_for,
            me,
        ));
        let whole = |text: String| vec![Problem::whole(text)];
        // A command gets the path as text.
        let Some(root) = self.root.to_str() else {
            return Err(whole(format!(
                "The folder Project Transfer keeps its data in on {me} has a path that isn't \
                 text, so a command can't be given a file in it."
            )));
        };
        if Os::current() == Os::Windows {
            found.extend(too_long(root, inputs, sent, me));
        }
        if !found.is_empty() {
            return Err(found);
        }
        // Each is below the most a run takes, so they add up.
        let bytes: u64 = sent.iter().map(|f| f.size).sum();
        let me_ = capital(me);
        make_dir(&self.root, true).map_err(|e| {
            whole(format!(
                "{me_} has no folder for the files at {}: {e}.",
                self.root.display()
            ))
        })?;
        {
            let mut waiting = lock(&self.waiting);
            if *waiting + bytes > MAX_WAITING {
                return Err(whole(format!(
                    "{me_} already holds {} of files for other runs, and keeps at most {} at \
                     once. Try again once those runs have ended.",
                    units::size(*waiting),
                    units::size(MAX_WAITING)
                )));
            }
            // Files for other runs may still be on their way, so the room
            // they take may not be gone from the disk yet.
            // A run that brings nothing takes no room.
            if bytes > 0
                && let Some(free) = space::free(&self.root)
                && free < *waiting + bytes + KEEP_FREE
            {
                let others = match *waiting {
                    0 => String::new(),
                    n => format!(", files for other runs can take {} more", units::size(n)),
                };
                return Err(whole(format!(
                    "The disk {me} keeps them on has {} free. The files need {}{others}, and \
                     {} is kept free for everything else. Make room on it, then try again.",
                    units::size(free),
                    units::size(bytes),
                    units::size(KEEP_FREE)
                )));
            }
            *waiting += bytes;
        }
        // Made now, and gone with it whatever happens next.
        let mut folder = RunFolder {
            path: PathBuf::new(),
            inputs: inputs.to_vec(),
            sent: sent.to_vec(),
            bytes,
            me: me.to_string(),
            store: self.clone(),
        };
        folder.path = self.new_run().map_err(|e| {
            whole(format!(
                "{me_} couldn't make a folder for the files in {}: {e}.",
                self.root.display()
            ))
        })?;
        for input in inputs {
            make_dir(&folder.dir(input), false)
                .map_err(|e| whole(format!("{me_} couldn't make a folder for the files: {e}.")))?;
        }
        Ok(folder)
    }

    /// A folder no other run has.
    fn new_run(&self) -> std::io::Result<PathBuf> {
        loop {
            let id = uuid::Uuid::new_v4().simple().to_string();
            let path = self.root.join(&id[..RUN_ID]);
            match make_dir(&path, false) {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                made => return made.map(|()| path),
            }
        }
    }

    /// The bytes kept for runs just now.
    pub fn waiting(&self) -> u64 {
        *lock(&self.waiting)
    }
}

/// The characters in the name of a run's folder.
const RUN_ID: usize = 8;

/// A run's files on this computer, which go when this is dropped.
#[derive(Debug)]
pub struct RunFolder {
    pub(super) path: PathBuf,
    inputs: Vec<FileInput>,
    pub(super) sent: Vec<SentFile>,
    bytes: u64,
    /// This computer, as whoever sent the files knows it.
    pub(super) me: String,
    store: Arc<Store>,
}

impl RunFolder {
    pub fn inputs(&self) -> &[FileInput] {
        &self.inputs
    }

    pub fn files(&self) -> &[SentFile] {
        &self.sent
    }

    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    fn dir(&self, input: &FileInput) -> PathBuf {
        self.path.join(input.place.to_string())
    }

    /// The values the command gets for its inputs that take files: the
    /// path of the file for one that takes a file, or of the folder that
    /// holds them for one that takes several.
    pub fn values(&self) -> Vec<(String, String)> {
        let at = |i: &FileInput| match i.takes {
            Files::One => {
                let file = self.sent.iter().find(|f| f.var == i.var);
                file.map_or_else(|| self.dir(i), |f| self.dir(i).join(&f.name))
            }
            Files::Any | Files::AtLeastOne => self.dir(i),
        };
        let values = self.inputs.iter().map(|i| {
            let path = at(i);
            (i.var.clone(), path.to_string_lossy().into_owned())
        });
        values.collect()
    }

    /// The files for each input, where their copies are.
    pub fn kept(&self) -> Vec<(String, Vec<PathBuf>)> {
        let each = self.inputs.iter().map(|i| {
            let mine = self.sent.iter().filter(|f| f.var == i.var);
            let paths = mine.map(|f| self.dir(i).join(&f.name));
            (i.var.clone(), paths.collect())
        });
        each.collect()
    }

    /// Each file with where its copy is.
    pub fn copies(&self) -> impl Iterator<Item = (&SentFile, PathBuf)> {
        let each = self.sent.iter();
        each.filter_map(|f| Some((f, self.place_of(f)?)))
    }

    /// Where `f`, one of the files announced, goes.
    pub(super) fn place_of(&self, f: &SentFile) -> Option<PathBuf> {
        let input = self.inputs.iter().find(|i| i.var == f.var)?;
        Some(self.dir(input).join(&f.name))
    }
}

impl Drop for RunFolder {
    fn drop(&mut self) {
        // Made empty when making it failed.
        if !self.path.as_os_str().is_empty()
            && let Err(e) = fs::remove_dir_all(&self.path)
            && e.kind() != ErrorKind::NotFound
        {
            tracing::warn!(
                "couldn't remove the files of a run at {}: {e}. They go when Project \
                 Transfer next starts.",
                self.path.display()
            );
        }
        let mut waiting = lock(&self.store.waiting);
        *waiting = waiting.saturating_sub(self.bytes);
    }
}

/// Files whose copies would have paths too long for many programs on
/// Windows, in run folders under `root`.
fn too_long(root: &str, inputs: &[FileInput], sent: &[SentFile], me: &str) -> Vec<Problem> {
    let found = sent.iter().filter_map(|f| {
        let input = inputs.iter().find(|i| i.var == f.var)?;
        let path = copy_path_len(root, input.place, &f.name);
        (path > MAX_PATH_WINDOWS).then(|| {
            Problem::of(
                &f.var,
                format!(
                    "`{}` has too long a name for {me}, which runs Windows: its copy's path \
                     there would have {path} characters, and many programs take at most \
                     {MAX_PATH_WINDOWS}. Give it a shorter name, then try again.",
                    super::cut(&f.name)
                ),
            )
        })
    });
    found.collect()
}

/// The characters, as Windows counts them, in the path of the copy of a
/// file called `name` for the input in `place`: `<root>\<run>\<place>\<name>`.
pub(super) fn copy_path_len(root: &str, place: usize, name: &str) -> usize {
    let units = |s: &str| s.encode_utf16().count();
    units(root) + 1 + RUN_ID + 1 + place.to_string().len() + 1 + units(name)
}

pub(super) fn clash(name: &str, me: &str) -> String {
    format!(
        "`{name}` has the same name as another file for its input on {me}'s disk, which \
         takes some names that differ for one. Rename one of them, then try again."
    )
}

/// `me` to start a sentence with.
pub(super) fn capital(me: &str) -> String {
    let mut chars = me.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A folder that only this user opens; `parents` makes those above it too.
fn make_dir(at: &Path, parents: bool) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(parents);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(at)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
