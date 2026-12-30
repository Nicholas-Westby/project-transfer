//! One copy of the app per data home. Two copies sharing one would share an
//! identity and every file in it, each overwriting what the other saved. A
//! desktop launcher starts a new process every time, so a second copy asks
//! the first to bring its window forward and closes. Copies with data homes
//! of their own, as `DEVELOPMENT.md` runs them, don't meet here.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tracing::warn;

/// Locked for as long as a copy runs; the system lets go when it ends,
/// however it ends.
const LOCK: &str = "instance.lock";
/// Left by a second copy for the first, which removes it and comes forward.
const SHOW: &str = "show-window";
/// Left by the command line for the copy that is open, which removes it and
/// closes, so that a restore has the data home to itself.
const CLOSE: &str = "close-to-restore";
/// Often enough that the window seems to answer the click itself.
const POLL: Duration = Duration::from_millis(250);
/// How long a copy may leave a request to close alone before it counts as
/// one that is at work.
const BUSY: Duration = Duration::from_secs(5);
/// How long one that took the request may take to close.
const CLOSES: Duration = Duration::from_secs(30);
/// How long a second copy waits for the first to come forward. The command
/// line has the data home for a moment too, and comes forward for nobody.
const ANSWERS: Duration = Duration::from_secs(5);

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
    claim_within(home, ANSWERS)
}

fn claim_within(home: &Path, answers: Duration) -> io::Result<Claim> {
    if let Some(guard) = hold(home)? {
        return Ok(Claim::Only(guard));
    }
    let request = home.join(SHOW);
    std::fs::write(&request, b"")?;
    let asked = Instant::now();
    // Taken, the request has been answered, and this copy can go.
    while request.exists() && asked.elapsed() < answers {
        std::thread::sleep(Duration::from_millis(50));
        if let Some(guard) = hold(home)? {
            return Ok(Claim::Only(guard));
        }
    }
    Ok(Claim::Taken)
}

/// `claim` for what opens no window: a copy that has the data home already
/// is told nothing.
pub(crate) fn hold(home: &Path) -> io::Result<Option<Guard>> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(home.join(LOCK))?;
    let lock = match file.try_lock() {
        Ok(()) => Some(file),
        Err(TryLockError::WouldBlock) => return Ok(None),
        // Some network disks can't lock files; running without the guard
        // beats not running at all.
        Err(TryLockError::Error(e)) => {
            warn!("could not make sure no other copy uses this data folder: {e}");
            None
        }
    };
    // A request left while no copy ran was for one that has gone.
    for request in [SHOW, CLOSE] {
        let _ = std::fs::remove_file(home.join(request));
    }
    let show = home.join(SHOW);
    Ok(Some(Guard { _lock: lock, show }))
}

/// Has the copy that is open close, and takes the data home. A copy that is
/// at work stays open, and so does one from before it could be asked. Says
/// too whether one closed for this: another command line that had the data
/// home was only done with it.
pub(crate) fn close_other(home: &Path) -> anyhow::Result<(Guard, bool)> {
    close_within(home, BUSY, CLOSES)
}

fn close_within(home: &Path, busy: Duration, closes: Duration) -> anyhow::Result<(Guard, bool)> {
    let request = home.join(CLOSE);
    std::fs::write(&request, b"")?;
    let asked = Instant::now();
    loop {
        let left = request.exists();
        if let Some(held) = hold(home)? {
            return Ok((held, !left));
        }
        // The copy that will close has removed it, so one that is still
        // there to remove was not taken, and won't be any more.
        if asked.elapsed() > busy && take(&request) {
            anyhow::bail!(
                "Project Transfer is open and at work, so nothing was restored. Finish or stop \
                 its transfers and commands and answer its requests, or close it. Then run this \
                 again."
            );
        }
        anyhow::ensure!(
            asked.elapsed() < closes,
            "Project Transfer was asked to close and is still open. Nothing was restored. Close \
             it, then run this again."
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Whether the command line asked the copy at `home` to close. Once that
/// copy knows that it will, it takes the request with `take_close`.
pub(crate) fn close_asked(home: &Path) -> bool {
    home.join(CLOSE).exists()
}

/// Whether the request was still there to take.
pub(crate) fn take_close(home: &Path) -> bool {
    take(&home.join(CLOSE))
}

impl Guard {
    /// Whether another copy asked for the window since the last call.
    pub fn show_asked(&self) -> bool {
        take(&self.show)
    }

    /// Brings the window forward each time another copy asks, and has
    /// `close` look whether the command line asked this one to close.
    pub fn answer_requests(&self, ctx: &egui::Context, close: impl Fn() + Send + 'static) {
        let (show, ctx) = (self.show.clone(), ctx.clone());
        let watch = move || {
            loop {
                std::thread::sleep(POLL);
                close();
                if take(&show) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    ctx.request_repaint();
                }
            }
        };
        let named = std::thread::Builder::new().name("requests".into());
        if let Err(e) = named.spawn(watch) {
            warn!("could not watch for requests to show or close the window: {e}");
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
    use std::sync::mpsc::RecvTimeoutError;

    /// Lets the test's own copy at `home` look for the request like an open
    /// one, which closes only if it isn't at work.
    fn asked(home: &Path, at_work: bool, first: Guard) -> anyhow::Result<(Guard, bool)> {
        let (done, over) = std::sync::mpsc::channel::<()>();
        std::thread::scope(|scope| {
            scope.spawn(move || {
                let look = Duration::from_millis(5);
                while over.recv_timeout(look) == Err(RecvTimeoutError::Timeout) {
                    if close_asked(home) && !at_work && take_close(home) {
                        break;
                    }
                }
                drop(first);
            });
            let got = close_within(home, Duration::from_millis(300), CLOSES);
            drop(done);
            got
        })
    }

    #[test]
    fn an_open_copy_closes_for_the_command_line_unless_it_is_at_work() {
        let home = tempfile::tempdir().unwrap();
        let first = only(home.path());
        assert!(hold(home.path()).unwrap().is_none());
        assert!(!first.show_asked(), "it was told nothing");
        let (held, closed) = asked(home.path(), false, first).unwrap();
        assert!(closed && !close_asked(home.path()));
        let refused = asked(home.path(), true, held).err().unwrap();
        assert!(refused.to_string().contains("at work"), "{refused}");
        assert!(!close_asked(home.path()), "it is not left to close later");
    }

    /// Lets go of `held` after a while, as the command line does, which
    /// answers nothing.
    fn soon_let_go<T>(held: Guard, meanwhile: impl FnOnce() -> T) -> T {
        std::thread::scope(|scope| {
            scope.spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                drop(held);
            });
            meanwhile()
        })
    }

    #[test]
    fn an_app_opened_while_the_command_line_has_the_data_home_opens_after_it() {
        let home = tempfile::tempdir().unwrap();
        let held = only(home.path());
        let claimed = soon_let_go(held, || claim_within(home.path(), CLOSES).unwrap());
        assert!(matches!(claimed, Claim::Only(g) if !g.show_asked()));
    }

    #[test]
    fn a_restore_that_waited_for_another_one_says_of_no_copy_that_it_closed() {
        let home = tempfile::tempdir().unwrap();
        let held = only(home.path());
        let waits = || close_within(home.path(), CLOSES, CLOSES).unwrap();
        assert!(!soon_let_go(held, waits).1);
    }

    #[test]
    fn a_request_to_close_left_while_no_copy_ran_is_dropped() {
        let home = tempfile::tempdir().unwrap();
        std::fs::write(home.path().join(CLOSE), b"").unwrap();
        let _first = only(home.path());
        assert!(!close_asked(home.path()));
    }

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
        let second = claim_within(home.path(), Duration::ZERO).unwrap();
        assert!(matches!(second, Claim::Taken));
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
