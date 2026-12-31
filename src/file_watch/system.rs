//! What the system tells of the folders: ReadDirectoryChangesW on Windows,
//! FSEvents on a Mac and inotify on Linux, through the `notify` crate.

use super::{Asks, Place, Slow};
use notify::event::ModifyKind;
use notify::{
    Config, ErrorKind, Event, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::Notify;

pub(super) struct System {
    watcher: Mutex<RecommendedWatcher>,
    /// As the system names them in what it says.
    places: Arc<Mutex<Vec<Place>>>,
    asks: Asks,
}

/// What the system said since anyone asked.
#[derive(Default)]
pub(super) struct Said {
    pub(super) changed: bool,
    /// It lost track, so there may have been something or not.
    pub(super) unsure: bool,
    /// New ones, for a system that watches each by itself.
    pub(super) folders: Vec<PathBuf>,
    /// One of the places itself was removed.
    pub(super) gone: bool,
    /// It may tell no more of one of them.
    pub(super) gave_up: bool,
}

#[derive(Default)]
pub(super) struct Nudge {
    said: Mutex<Said>,
    wake: Notify,
}

impl Nudge {
    fn say(&self, say: impl FnOnce(&mut Said)) {
        say(&mut lock(&self.said));
        self.wake.notify_one();
    }

    pub(super) async fn told(&self) {
        self.wake.notified().await;
    }

    pub(super) fn take(&self) -> Said {
        std::mem::take(&mut lock(&self.said))
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl System {
    /// Watches those of `places` that are there, and `folders` in them by
    /// themselves if it `asks` for that.
    pub(super) fn start(
        places: &[Place],
        folders: &[PathBuf],
        asks: Asks,
        nudge: Arc<Nudge>,
    ) -> Result<System, Slow> {
        let known: Vec<Place> = places.iter().map(known_as).collect();
        let places = Arc::new(Mutex::new(known.clone()));
        let theirs = places.clone();
        let hears = move |told: notify::Result<Event>| heard(&lock(&theirs), asks, &nudge, told);
        // Reading files, as each pass does, is no change.
        let config = Config::default().with_event_kinds(EventKindMask::CORE);
        let mut watcher = RecommendedWatcher::new(hears, config).map_err(|e| slow(&e))?;
        let mode = match asks {
            Asks::Trees => RecursiveMode::Recursive,
            Asks::Each | Asks::Nothing => RecursiveMode::NonRecursive,
        };
        for p in known.iter().filter(|p| p.root.is_dir()) {
            watcher.watch(&p.root, mode).map_err(|e| slow(&e))?;
        }
        let system = System {
            watcher: Mutex::new(watcher),
            places,
            asks,
        };
        if asks == Asks::Each {
            system.watch_all(folders)?;
        }
        Ok(system)
    }

    /// Goes by the rules of `places` from now on, as the newest look read
    /// them.
    pub(super) fn goes_by(&self, places: &[Place]) {
        for (ours, new) in lock(&self.places).iter_mut().zip(places) {
            ours.rules = new.rules.clone();
        }
    }

    /// Each of `folders` by itself. One that is watched already stays so.
    pub(super) fn watch_all(&self, folders: &[PathBuf]) -> Result<(), Slow> {
        folders.iter().try_for_each(|f| self.watch(f))
    }

    /// Folders that weren't there when it started, with those in them.
    pub(super) fn add(&self, folders: Vec<PathBuf>) -> Result<(), Slow> {
        let places = lock(&self.places).clone();
        let mut rest = folders;
        while let Some(at) = rest.pop() {
            self.watch(&at)?;
            let inside = std::fs::read_dir(&at).into_iter().flatten().flatten();
            for item in inside.filter(|i| i.file_type().is_ok_and(|t| t.is_dir())) {
                let path = item.path();
                if !left_out(&places, &path, true) {
                    rest.push(path);
                }
            }
        }
        Ok(())
    }

    fn watch(&self, at: &Path) -> Result<(), Slow> {
        debug_assert!(self.asks == Asks::Each);
        match lock(&self.watcher).watch(at, RecursiveMode::NonRecursive) {
            Err(e) if matches!(e.kind, ErrorKind::MaxFilesWatch) => Err(slow(&e)),
            // Gone again by now, most likely, and the folder it was in tells.
            _ => Ok(()),
        }
    }
}

/// Whether the system tells of what changes in `places`. Linux doesn't on a
/// disk that Plan 9's protocol brings in, such as a drive of Windows in WSL:
/// a folder there is another one to it each time it is looked up, and what
/// it watches is the one of before.
pub(super) fn tells(places: &[Place]) -> bool {
    #[cfg(target_os = "linux")]
    let told = |p: &Place| crate::mounts::of(&p.root).is_none_or(|m| m.kind != "9p");
    #[cfg(not(target_os = "linux"))]
    let told = |_: &Place| true;
    places.iter().all(told)
}

/// `p` as the system names it in what it says: a Mac by where the folder
/// really is, the others by the path they were given.
fn known_as(p: &Place) -> Place {
    let mut p = p.clone();
    if cfg!(target_os = "macos")
        && let Ok(real) = p.root.canonicalize()
    {
        p.root = real;
    }
    p
}

fn slow(e: &notify::Error) -> Slow {
    tracing::debug!("the system can't tell of changes: {e}");
    match e.kind {
        ErrorKind::MaxFilesWatch => Slow::OutOfWatches,
        _ => Slow::Untold,
    }
}

/// Runs on the system's thread for every change, also of the thousands in an
/// ignored folder, which end here.
fn heard(places: &[Place], asks: Asks, nudge: &Nudge, told: notify::Result<Event>) {
    let Ok(event) = told else {
        // Windows says this last of a folder on a drive that went away.
        return nudge.say(|s| (s.unsure, s.gave_up) = (true, true));
    };
    if event.need_rescan() {
        return nudge.say(|s| s.unsure = true);
    }
    let itself = matches!(event.kind, EventKind::Modify(m) if !matches!(m, ModifyKind::Name(_)));
    for path in &event.paths {
        if left_out(places, path, false) {
            continue;
        }
        let is_dir = path.symlink_metadata().ok().map(|m| m.is_dir());
        // What isn't there any more can have been either.
        if is_dir.unwrap_or(true) && left_out(places, path, true) {
            continue;
        }
        if is_dir == Some(true) {
            // A folder changes as something in it does, which is told too.
            if itself {
                continue;
            }
            if asks == Asks::Each {
                nudge.say(|s| s.folders.push(path.clone()));
            }
        }
        nudge.say(|s| s.changed = true);
        if matches!(event.kind, EventKind::Remove(_)) && places.iter().any(|p| p.root == *path) {
            nudge.say(|s| s.gone = true);
        }
        // What the rules leave out may be other files from now on.
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if !itself && places.iter().any(|p| p.rules.is_marker(&name)) {
            nudge.say(|s| s.unsure = true);
        }
    }
}

fn left_out(places: &[Place], path: &Path, is_dir: bool) -> bool {
    let mut at = places.iter().filter_map(|p| {
        let rel = path.strip_prefix(&p.root).ok()?;
        let rel = rel.to_string_lossy();
        let rel = rel.replace(std::path::MAIN_SEPARATOR, "/");
        Some(!rel.is_empty() && p.rules.leaves_out(&rel, is_dir))
    });
    at.next().unwrap_or(false)
}
