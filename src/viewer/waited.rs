//! Work for a viewer, which may be gone before it is done.

use std::sync::Arc;
use tokio::task::{JoinError, spawn_blocking};

/// What `work` returns, done on a thread that may wait for a disk. It gets
/// what tells whether anybody still waits for it. Nobody does once this is
/// dropped, as when a viewer closes or another computer hangs up.
pub async fn while_awaited<R: Send + 'static>(
    work: impl FnOnce(&dyn Fn() -> bool) -> R + Send + 'static,
) -> Result<R, JoinError> {
    let waits = Arc::new(());
    let wanted = Arc::downgrade(&waits);
    let done = spawn_blocking(move || work(&|| wanted.strong_count() > 0)).await;
    drop(waits);
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[tokio::test]
    async fn work_is_told_once_nobody_waits_for_it() {
        let (tell, told) = channel();
        let (go, goes) = channel();
        let work = tokio::spawn(while_awaited(move |wanted| {
            tell.send(wanted()).unwrap();
            goes.recv().unwrap();
            tell.send(wanted()).unwrap();
        }));
        let first = spawn_blocking(move || (told.recv().unwrap(), told));
        let (wanted, told) = first.await.unwrap();
        assert!(wanted);
        work.abort();
        // Gone by the time it says so.
        assert!(work.await.unwrap_err().is_cancelled());
        go.send(()).unwrap();
        let then = spawn_blocking(move || told.recv().unwrap());
        assert!(!then.await.unwrap());
        assert!(while_awaited(|wanted| wanted()).await.unwrap());
    }
}
