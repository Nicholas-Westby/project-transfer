//! What ends with the app, whether its window closes or a signal tells it
//! to quit.

use super::{AppCore, ControlPort, Core, lock};

impl Core {
    fn stop_work(&self) {
        if let Some(d) = lock(&self.discovery).take() {
            d.stop();
        }
        self.runs.stop_all();
        self.shelf.clear();
    }

    fn forget_address(&self) {
        if matches!(self.control_port, ControlPort::At(_)) {
            crate::control::access::forget(self.shared.store.root());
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
            core.stop_work();
            core.forget_address();
            // Not `exit`, which first runs what C libraries, such as a
            // graphics driver, do last, while the window may still draw.
            // SAFETY: it takes a plain integer and never returns.
            unsafe { libc::_exit(0) }
        });
    }
}
