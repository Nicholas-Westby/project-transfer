//! How fast continuous pushes and pulls go about it. Tests have less time.

use crate::file_watch;
use crate::net::ContinuousTiming;
use std::time::Duration;

#[derive(Clone, Copy, Debug)]
pub struct ContinuousPace {
    /// Files have to be left alone for this long before they go.
    pub quiet: Duration,
    /// No change waits longer than this for the ones after it.
    pub most: Duration,
    /// How often the files are looked at where the system tells of changes.
    pub look: Duration,
    /// The same where it doesn't.
    pub often: Duration,
    /// How long another computer's stays on here that nothing is heard of.
    pub lost: Duration,
    /// The first wait before something is tried again, which grows.
    pub again: Duration,
    /// What counts as a minute without a change.
    pub minute: Duration,
    /// How long the app stays, as it closes, for the other computers to hear
    /// that theirs end. They do within milliseconds, unless one just went
    /// away.
    pub goodbye: Duration,
}

impl Default for ContinuousPace {
    fn default() -> Self {
        let files = file_watch::Timing::default();
        ContinuousPace {
            quiet: files.quiet,
            most: files.most,
            look: files.look,
            often: files.often,
            lost: ContinuousTiming::default().lost,
            again: Duration::from_secs(1),
            minute: Duration::from_secs(60),
            goodbye: Duration::from_secs(2),
        }
    }
}

impl ContinuousPace {
    pub(super) fn files(&self) -> file_watch::Timing {
        file_watch::Timing {
            quiet: self.quiet,
            most: self.most,
            look: self.look,
            often: self.often,
        }
    }

    pub(in crate::core) fn there(&self) -> ContinuousTiming {
        ContinuousTiming {
            lost: self.lost,
            files: self.files(),
        }
    }

    /// How long after a change it is known of at the latest, on either
    /// computer, also where the system tells of none.
    pub(super) fn known_by(&self) -> Duration {
        self.often + self.most + self.quiet
    }

    /// `time` as it goes by here.
    pub(super) fn scaled(&self, time: Duration) -> Duration {
        time.mul_f64(self.minute.as_secs_f64() / 60.0)
    }
}
