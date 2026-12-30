//! The previews that a sheet shows. Each is read once a card asks for it,
//! on a thread of its own, and all of them go once no sheet shows any.

use super::preview::{Look, Preview};
use crate::pictures::still::{Ask, By};
use crate::viewer::media::Why;
use egui::Context;
use std::collections::{HashMap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// How many files are read at once.
const READERS: usize = 2;
/// How many previews are kept: more than a window has room for, and those
/// just out of sight.
const KEPT: usize = 24;
/// How often the system is asked for a still that it has no time for.
const TRIES: u8 = 3;

/// Shared by the window and what reads for it.
#[derive(Clone)]
pub struct Previews(Arc<Mutex<Shelf>>);

/// What makes the preview of a file.
type Read = fn(&Path, Ask) -> Preview;

struct Shelf {
    read: Read,
    all: HashMap<PathBuf, Held>,
    /// What is still to be read, in the order it was asked for.
    waiting: VecDeque<PathBuf>,
    readers: usize,
    /// The last frame in which a sheet with some was drawn.
    frame: u64,
    /// The window had the keyboard then.
    focused: bool,
}

struct Held {
    preview: Option<Arc<Preview>>,
    /// The last frame that asked for it.
    asked: u64,
    /// On whose account the system gets the file. Once that was this
    /// computer's user it stays so.
    by: By,
    /// How often the system had no time for it.
    late: u8,
}

impl Default for Previews {
    fn default() -> Previews {
        Previews::made_by(Preview::of_file)
    }
}

impl Previews {
    /// Such as `read` makes them, which in a test stands in for another
    /// system than the one it runs on.
    pub fn made_by(read: Read) -> Previews {
        Previews(Arc::new(Mutex::new(Shelf {
            read,
            all: HashMap::new(),
            waiting: VecDeque::new(),
            readers: 0,
            frame: 0,
            focused: false,
        })))
    }

    /// What shows of the file at `path`: None while it is read, after which
    /// the window is drawn again. What shows only if this computer's user
    /// asks is read again once `by` says so.
    pub fn of(&self, ctx: &Context, path: &Path, by: By) -> Option<Arc<Preview>> {
        let frame = ctx.cumulative_frame_nr();
        let mut shelf = self.shelf();
        shelf.frame = frame;
        if let Some(held) = shelf.all.get_mut(path) {
            held.asked = frame;
            let asks = by == By::User && held.by == By::Other;
            if asks {
                held.by = by;
            }
            let read = held.preview.clone();
            let why = read.as_ref().and_then(|p| p.why());
            if asks && why == Some(Why::Unasked) {
                self.read(&mut shelf, ctx, path);
            }
            return read;
        }
        let held = Held {
            preview: None,
            asked: frame,
            by,
            late: 0,
        };
        shelf.all.insert(path.to_path_buf(), held);
        self.read(&mut shelf, ctx, path);
        None
    }

    /// Has `path` read by one of the threads that do.
    fn read(&self, shelf: &mut Shelf, ctx: &Context, path: &Path) {
        shelf.line_up(path);
        if shelf.readers >= READERS {
            return;
        }
        let (all, ctx) = (self.clone(), ctx.clone());
        let named = std::thread::Builder::new().name("previews".into());
        // One that can't start leaves its files to the next that asks.
        if named.spawn(move || all.read_waiting(&ctx)).is_ok() {
            shelf.readers += 1;
        }
    }

    fn read_waiting(&self, ctx: &Context) {
        let read = self.shelf().read;
        while let Some((path, by)) = self.next() {
            let wanted = || self.shelf().shows(&path);
            let ask = Ask {
                by,
                wanted: &wanted,
            };
            let read = catch_unwind(AssertUnwindSafe(|| read(&path, ask)));
            let preview = read.unwrap_or_else(|_| Preview {
                size: 0,
                look: Look::Failed("reading it stopped unexpectedly".into()),
            });
            self.shelf().keep(&path, preview);
            ctx.request_repaint();
        }
    }

    /// The next file to read and on whose account, or None once there is no
    /// more to do for the thread that asks.
    fn next(&self) -> Option<(PathBuf, By)> {
        let mut shelf = self.shelf();
        while let Some(path) = shelf.waiting.pop_front() {
            if shelf.shows(&path) {
                let by = shelf.all[&path].by;
                return Some((path, by));
            }
            // Scrolled away before its turn: it is asked for again.
            shelf.all.remove(&path);
        }
        shelf.readers -= 1;
        None
    }

    /// Call it at the end of each frame. Once no sheet shows any, all of
    /// them go. When the window gets the keyboard back they are read again,
    /// as another program may have changed the files since.
    pub fn tidy(&self, ctx: &Context) {
        let (frame, focused) = (ctx.cumulative_frame_nr(), ctx.input(|i| i.focused));
        let mut shelf = self.shelf();
        let before = std::mem::replace(&mut shelf.focused, focused);
        let back = focused && !before;
        if shelf.all.is_empty() {
            return;
        }
        if shelf.frame < frame {
            shelf.all.clear();
            shelf.waiting.clear();
        } else if back {
            let again: Vec<_> = shelf.all.keys().cloned().collect();
            for path in again {
                self.read(&mut shelf, ctx, &path);
            }
            shelf.all.values_mut().for_each(|held| held.late = 0);
        }
    }

    /// What was read of the file at `path`, if it still shows.
    pub fn read_of(&self, path: &Path) -> Option<Arc<Preview>> {
        self.shelf().all.get(path)?.preview.clone()
    }

    /// The same for a card that is out of sight. Its sheet shows, so what was
    /// read for it stays: with a long text open, or for a moment as the
    /// window is made smaller, none of its cards may be in sight.
    pub fn out_of_sight(&self, ctx: &Context, path: &Path) -> Option<Arc<Preview>> {
        self.shelf().frame = ctx.cumulative_frame_nr();
        self.read_of(path)
    }

    /// Whether some are still being read.
    pub fn reads(&self) -> bool {
        self.shelf().readers > 0
    }

    fn shelf(&self) -> MutexGuard<'_, Shelf> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Shelf {
    /// The file at `path` is to be read, once however often that is said.
    fn line_up(&mut self, path: &Path) {
        if !self.waiting.iter().any(|waits| waits == path) {
            self.waiting.push_back(path.to_path_buf());
        }
    }

    /// Whether the card of the file at `path` is in sight, or was in the
    /// frame before: those of a frame are drawn one after the other.
    fn shows(&self, path: &Path) -> bool {
        let held = self.all.get(path);
        held.is_some_and(|held| held.asked + 1 >= self.frame)
    }

    /// Takes in what was read of the file at `path`.
    fn keep(&mut self, path: &Path, mut preview: Preview) {
        let shows = self.shows(path);
        // Its sheet may have closed meanwhile.
        let Some(held) = self.all.get_mut(path) else {
            return;
        };
        let again = match preview.why() {
            // Its user asked to see it while it was read.
            Some(Why::Unasked) => held.by == By::User,
            // As in `next`.
            Some(Why::Late) if !shows => {
                self.all.remove(path);
                return;
            }
            Some(Why::Late) => {
                held.late += 1;
                held.late < TRIES
            }
            _ => false,
        };
        if held.late >= TRIES {
            preview = preview.settled();
        }
        held.preview = Some(Arc::new(preview));
        if again {
            self.line_up(path);
        }
        self.make_room();
    }

    /// Those that were in sight longest ago go first.
    fn make_room(&mut self) {
        while self.all.len() > KEPT {
            let old = self.all.iter().filter(|(_, held)| held.preview.is_some());
            let Some((path, held)) = old.min_by_key(|(_, held)| held.asked) else {
                return;
            };
            if held.asked >= self.frame {
                return;
            }
            let path = path.clone();
            self.all.remove(&path);
        }
    }
}

/// Which files they are of is for nobody else to know.
impl std::fmt::Debug for Previews {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} previews", self.shelf().all.len())
    }
}

#[cfg(test)]
#[path = "previews_tests.rs"]
mod tests;
