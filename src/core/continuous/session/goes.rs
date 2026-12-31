//! How far the files of a pass are, which its row and the bar tell of those
//! that take a while.

use crate::core::continuous::state::OnNow;
use crate::transfer::Progress;
use std::time::Duration;
use tokio::time::Instant;

/// Files that take longer than this are told of while they go. What is there
/// and gone again is only a flicker.
const SAID_AFTER: Duration = Duration::from_millis(700);
/// How often it is told anew.
const ANEW: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(super) struct Goes {
    files: u64,
    /// Bytes of their content, and how many of them went.
    all: u64,
    done: u64,
    /// When it is told next, once files go.
    pub(super) due: Option<Instant>,
}

impl Goes {
    pub(super) fn begins(&mut self, files: u64) {
        self.files = files;
        self.due = Some(Instant::now() + SAID_AFTER);
    }

    pub(super) fn heard(&mut self, p: Progress) {
        match p {
            Progress::Started { total_bytes, .. } => self.all = total_bytes,
            Progress::File { bytes_done, .. } => self.done = bytes_done,
            Progress::Done(_) | Progress::Failed(_) => {}
        }
    }

    pub(super) fn told(&mut self) -> OnNow {
        self.due = Some(Instant::now() + ANEW);
        // One that grew since the look has more than all of it.
        let part = |all: u64| (self.done.saturating_mul(100) / all).min(99) as u8;
        OnNow::Moving {
            files: self.files,
            percent: (self.all > 0).then(|| part(self.all)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn it_tells_how_much_of_the_files_went() {
        let mut g = Goes::default();
        assert_eq!(g.due, None);
        g.begins(3);
        assert_eq!(g.due, Some(Instant::now() + SAID_AFTER));
        let now = |percent| OnNow::Moving { files: 3, percent };
        assert_eq!(g.told(), now(None), "of removals nothing else is known");
        g.heard(Progress::Started {
            total_files: 3,
            total_bytes: 1000,
        });
        assert_eq!(g.told(), now(Some(0)));
        for (bytes_done, percent) in [(617, 61), (1000, 99), (5000, 99)] {
            let rel = "a.md".into();
            g.heard(Progress::File { rel, bytes_done });
            assert_eq!(g.told(), now(Some(percent)));
        }
        assert_eq!(g.due, Some(Instant::now() + ANEW));
    }
}
