//! Keeps an error behind the output that was printed before it.
//!
//! Each comes through a pipe of its own, read by a thread of its own. The
//! error that ends a command is a line, and the output before it may be
//! thousands, so without this it would come out ahead of many of them.

use std::io::{self, Read};
use std::process::{ChildStderr, ChildStdout};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

#[cfg(unix)]
type Pipe = std::os::fd::OwnedFd;
#[cfg(windows)]
type Pipe = std::os::windows::io::OwnedHandle;

/// The two pipes of a command. A read of the second gives what it got once
/// all that the first held at that moment has been handed on. A line with no
/// end yet counts as that, though another computer gets it once it is whole.
pub(super) fn in_order(output: ChildStdout, errors: ChildStderr) -> (Output, Errors) {
    #[cfg(unix)]
    let pipe = std::os::fd::AsFd::as_fd(&output).try_clone_to_owned();
    #[cfg(windows)]
    let pipe = std::os::windows::io::AsHandle::as_handle(&output).try_clone_to_owned();
    let way = Arc::new(Way {
        on: Mutex::new(On {
            // Without it an error waits only for what is out of the pipe.
            pipe: pipe.ok(),
            read: 0,
            passed: 0,
        }),
        moved: Condvar::new(),
    });
    let output = Output {
        from: output,
        way: way.clone(),
    };
    (output, Errors { from: errors, way })
}

/// How far the output is on its way.
struct Way {
    on: Mutex<On>,
    moved: Condvar,
}

struct On {
    /// Only to see how much is in it. Closed with the output's own end, or a
    /// command would go on printing to nobody.
    pipe: Option<Pipe>,
    /// How many bytes were read of it, and how many of those handed on.
    read: u64,
    passed: u64,
}

impl On {
    fn unread(&self) -> u64 {
        self.pipe.as_ref().map_or(0, unread)
    }
}

impl Way {
    fn on(&self) -> MutexGuard<'_, On> {
        self.on.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// All that was read is handed on.
    fn pass(&self) {
        let mut on = self.on();
        on.passed = on.read;
        self.moved.notify_all();
    }

    /// Waits for what the command has printed so far and no more, so output
    /// without end doesn't keep an error waiting.
    fn wait(&self) {
        let on = self.on();
        let so_far = on.read + on.unread();
        let ahead = |on: &mut On| on.pipe.is_some() && on.passed < so_far;
        drop(self.moved.wait_while(on, ahead));
    }
}

/// The pipe of a command's output.
pub(super) struct Output {
    from: ChildStdout,
    way: Arc<Way>,
}

impl Read for Output {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // Whoever asks for more has handed on what it had.
        self.way.pass();
        wait_for_some(&mut self.from);
        // Taken and counted in one: an error that comes in between would find
        // it neither in the pipe nor on its way. Not where there is none after
        // all: that read may wait, and errors would with it.
        let on = self.way.on();
        let some = on.unread() > 0;
        let on = some.then_some(on);
        let n = self.from.read(buf)?;
        on.unwrap_or_else(|| self.way.on()).read += n as u64;
        Ok(n)
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        self.way.on().pipe = None;
        self.way.moved.notify_all();
    }
}

/// The pipe of its errors.
pub(super) struct Errors {
    from: ChildStderr,
    way: Arc<Way>,
}

impl Read for Errors {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.from.read(buf)?;
        self.way.wait();
        Ok(n)
    }
}

/// Returns once there is something to read or nothing more will come, and
/// leaves it in the pipe. It may return early: whoever reads then waits.
#[cfg(unix)]
fn wait_for_some(from: &mut ChildStdout) {
    let mut asked = libc::pollfd {
        fd: std::os::fd::AsRawFd::as_raw_fd(from),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: it is one entry, and `from` keeps its descriptor open.
    unsafe { libc::poll(&raw mut asked, 1, -1) };
}

/// A read for no bytes ends with the next write and takes nothing of it. One
/// for more would have its bytes from the write itself, some time before the
/// thread that counts them runs again.
#[cfg(windows)]
fn wait_for_some(from: &mut ChildStdout) {
    let _ = from.read(&mut []);
}

/// How many bytes `pipe` holds that nobody has read.
#[cfg(unix)]
fn unread(pipe: &Pipe) -> u64 {
    use std::os::fd::AsRawFd;
    let mut n: libc::c_int = 0;
    // SAFETY: FIONREAD writes one int, and `pipe` keeps the descriptor open.
    let asked = unsafe { libc::ioctl(pipe.as_raw_fd(), libc::FIONREAD, &raw mut n) };
    if asked == 0 { n.max(0) as u64 } else { 0 }
}

#[cfg(windows)]
fn unread(pipe: &Pipe) -> u64 {
    use std::os::windows::io::AsRawHandle;
    use std::ptr::null_mut;
    use windows_sys::Win32::System::Pipes::PeekNamedPipe;
    let (pipe, mut n) = (pipe.as_raw_handle(), 0);
    // SAFETY: `pipe` is open while it is borrowed, and only the number asked
    // for is written: the other places are null.
    let asked = unsafe { PeekNamedPipe(pipe, null_mut(), 0, null_mut(), &mut n, null_mut()) };
    if asked == 0 { 0 } else { n.into() }
}

#[cfg(test)]
#[path = "commands_order_tests.rs"]
mod tests;
