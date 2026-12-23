//! One copy of the app per data home. Two copies sharing one would share an
//! identity and every file in it, each overwriting what the other saved. A
//! desktop launcher starts a new process every time, so a second copy asks
//! the first to bring its window forward and closes. Copies with data homes
//! of their own, as `DEVELOPMENT.md` runs them, don't meet here.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tracing::warn;

/// Locked for as long as a copy runs; the system lets go when it ends,
/// however it ends.
const LOCK: &str = "instance.lock";
/// Left by a second copy for the first, which removes it and comes forward.
const SHOW: &str = "show-window";
/// Often enough that the window seems to answer the click itself.
const POLL: Duration = Duration::from_millis(250);

pub enum Claim {
    /// No other copy uses this data home. Keep the guard while the app runs.
    Only(Guard),
    /// Another copy uses it, and it has been asked to come forward.
    Taken,
}

/// This copy's hold on its data home, let go when dropped.
pub struct Guard {
    _lock: Option<File>,
    show: PathBuf,
}

/// Takes the data home at `home` for this copy, unless another has it.
pub fn claim(home: &Path) -> io::Result<Claim> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(home.join(LOCK))?;
    let show = home.join(SHOW);
    let lock = match file.try_lock() {
        Ok(()) => Some(file),
        Err(TryLockError::WouldBlock) => {
            std::fs::write(&show, b"")?;
            return Ok(Claim::Taken);
        }
        // Some network disks can't lock files; running without the guard
        // beats not running at all.
        Err(TryLockError::Error(e)) => {
            warn!("could not make sure no other copy uses this data folder: {e}");
            None
        }
    };
    // A request left while no copy ran was for one that has gone.
    let _ = std::fs::remove_file(&show);
    Ok(Claim::Only(Guard { _lock: lock, show }))
}

impl Guard {
    /// Whether another copy asked for the window since the last call.
    pub fn show_asked(&self) -> bool {
        take(&self.show)
    }

    /// Brings the window forward each time another copy asks.
    pub fn answer_show_requests(&self, ctx: &egui::Context) {
        let (show, ctx) = (self.show.clone(), ctx.clone());
        let watch = move || {
            loop {
                std::thread::sleep(POLL);
                if take(&show) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    ctx.request_repaint();
                }
            }
        };
        let named = std::thread::Builder::new().name("show-requests".into());
        if let Err(e) = named.spawn(watch) {
            warn!("could not watch for requests to show the window: {e}");
        }
    }
}

/// Removing the request is what answers it, so each is answered once.
fn take(show: &Path) -> bool {
    std::fs::remove_file(show).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn only(home: &Path) -> Guard {
        match claim(home).unwrap() {
            Claim::Only(g) => g,
            Claim::Taken => panic!("{} is taken", home.display()),
        }
    }

    #[test]
    fn a_second_copy_asks_the_first_to_come_forward() {
        let home = tempfile::tempdir().unwrap();
        let first = only(home.path());
        assert!(!first.show_asked());
        assert!(matches!(claim(home.path()).unwrap(), Claim::Taken));
        assert!(first.show_asked());
        assert!(!first.show_asked(), "each request is answered once");
    }

    /// A test beside this one that starts a program hands the new process
    /// every file this one has open, until it becomes that program. The lock
    /// is among them if it is open at that moment, and is then held a little
    /// longer than its guard lives. A copy that has ended holds nothing.
    fn once_let_go(home: &Path) -> Guard {
        let end = std::time::Instant::now() + Duration::from_secs(30);
        loop {
            match claim(home).unwrap() {
                Claim::Only(g) => return g,
                Claim::Taken if std::time::Instant::now() < end => {
                    std::thread::sleep(Duration::from_millis(5))
                }
                Claim::Taken => panic!("{} is taken", home.display()),
            }
        }
    }

    #[test]
    fn the_data_home_is_free_again_once_the_first_copy_ends() {
        let home = tempfile::tempdir().unwrap();
        drop(only(home.path()));
        let again = once_let_go(home.path());
        assert!(!again.show_asked());
    }

    #[test]
    fn copies_with_their_own_data_homes_run_side_by_side() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let _a = only(a.path());
        let _b = only(b.path());
    }

    #[test]
    fn a_request_left_while_no_copy_ran_is_dropped() {
        let home = tempfile::tempdir().unwrap();
        std::fs::write(home.path().join(SHOW), b"").unwrap();
        assert!(!only(home.path()).show_asked());
    }
}
