//! Where the command line's words show on Windows. The app is built for a
//! window there, so it gets no place in the terminal that it was started
//! from, and what it printed would show nowhere.

/// Takes a place in the terminal that started this program. Output that
/// goes to a file or another program still goes there.
#[cfg(windows)]
pub(crate) fn attach() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: a plain number in, and no memory. Where there is no terminal,
    // or this program has one, as a debug build does, it changes nothing.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

#[cfg(not(windows))]
pub(crate) fn attach() {}
