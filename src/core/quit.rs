//! What ends with the app, whether its window closes, a signal tells it to
//! quit or the command line asks it to close.

use super::{AppCore, ControlPort, Core, lock};
use crate::single_copy;

impl Core {
    fn stop_work(&self) {
        if let Some(d) = lock(&self.discovery).take() {
            d.stop();
        }
        let goodbye = self.end_continuous();
        self.runs.stop_all();
        self.shelf.clear();
        goodbye();
    }

    fn forget_address(&self) {
        if matches!(self.control_port, ControlPort::At(_)) {
            crate::control::access::forget(self.shared.store.root());
        }
    }

    /// Whether to close now, as the command line asked, to restore a backup.
    /// Not while anything goes on that the window's own Restore would wait
    /// for: the command line gives up after a while and says so.
    fn close_asked(&self) -> bool {
        let home = self.shared.store.root();
        single_copy::close_asked(home) && !self.at_work() && single_copy::take_close(home)
    }

    /// Ends the whole app as closing its window does. The window has no part
    /// in it: minimized, it draws nothing and so closes nothing.
    fn end(&self) -> ! {
        self.stop_work();
        self.forget_address();
        end_process()
    }
}

/// Not `exit`, which first runs what C libraries, such as a graphics driver,
/// do last, while the window may still draw.
fn end_process() -> ! {
    // SAFETY: it takes a plain integer and never returns.
    #[cfg(unix)]
    unsafe {
        libc::_exit(0)
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
        // SAFETY: this process's own handle, which is always valid.
        unsafe { TerminateProcess(GetCurrentProcess(), 0) };
        unreachable!("the process has ended")
    }
}

impl AppCore {
    /// Looks, each time it is called, whether the command line asked this
    /// copy to close, and closes it.
    pub fn closes_when_asked(&self) -> impl Fn() + Send + 'static {
        let core = self.core.clone();
        move || {
            if core.close_asked() {
                tracing::info!("the command line asked Project Transfer to close for a restore");
                core.end()
            }
        }
    }
}

impl Drop for AppCore {
    fn drop(&mut self) {
        self.core.stop_work();
        if let Some(rt) = self.runtime.take() {
            rt.shutdown_background();
        }
        // Nothing of this app answers at the address in the file any more.
        self.core.forget_address();
    }
}

#[cfg(unix)]
impl AppCore {
    /// From now on SIGTERM ends the whole app as closing its window does.
    /// The installer sends it before it replaces this copy, and Linux as
    /// its user logs out. Left to the system, it would end the app at once:
    /// a paired computer's run would go on here with nobody to stop it, and
    /// the control API's address and token would stay for programs to read.
    pub fn quit_when_told(&self) {
        use tokio::signal::unix::{SignalKind, signal};
        let Some(rt) = &self.runtime else { return };
        let _on = rt.enter();
        let mut told = match signal(SignalKind::terminate()) {
            Ok(told) => told,
            Err(e) => return tracing::warn!("a signal to quit would end the app at once: {e}"),
        };
        let core = self.core.clone();
        rt.spawn(async move {
            if told.recv().await.is_none() {
                return;
            }
            tracing::info!("a signal told Project Transfer to quit");
            // It waits for what the workers do meanwhile, such as telling
            // other computers. On one of them it would keep all of them from
            // it: the network is looked after by one at a time.
            tokio::task::spawn_blocking(move || core.end());
        });
    }
}
