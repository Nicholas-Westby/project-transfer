//! How many continuous pushes and pulls another computer may begin here.
//! Each shows over the window and in Activity.

use super::{All, Not, On, OnHere};
use crate::model::InstanceId;
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

/// At once.
const MOST: usize = 16;
/// In a minute.
const STARTS: usize = 20;
const MINUTE: Duration = Duration::from_secs(60);

/// Those that began in the last minute, and whose they were.
#[derive(Default)]
pub(super) struct Begun(Vec<(InstanceId, Instant)>);

impl All {
    /// Adds the one that `what` is, held by its first request.
    pub(super) fn begin(&mut self, what: OnHere, now: Instant) -> Result<(), Not> {
        let theirs = self.on.iter().filter(|o| o.what.peer == what.peer);
        if theirs.count() >= MOST {
            return Err(Not::No(
                "Too many continuous pushes and pulls are on between these two computers. Stop \
                 one, then try again.",
            ));
        }
        let begun = &mut self.begun.0;
        begun.retain(|(_, at)| now.saturating_duration_since(*at) < MINUTE);
        if begun.iter().filter(|(peer, _)| *peer == what.peer).count() >= STARTS {
            return Err(Not::No(
                "Too many continuous pushes and pulls were started between these two computers \
                 just now. Wait a minute, then try again.",
            ));
        }
        begun.push((what.peer, now));
        self.on.push(On {
            what,
            spare: Default::default(),
            came: Default::default(),
            over: CancellationToken::new(),
            held: 1,
            quiet: now,
            waits: false,
            watched: None,
            used: None,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Direction;
    use uuid::Uuid;

    fn push(peer: u128, n: u128) -> OnHere {
        OnHere {
            id: Uuid::from_u128(n),
            peer: InstanceId::from_u128(peer),
            project: Uuid::from_u128(3),
            direction: Direction::Push,
        }
    }

    #[test]
    fn one_computer_begins_only_so_many() {
        let (mut all, now) = (All::default(), Instant::now());
        for n in 0..MOST as u128 {
            assert!(all.begin(push(1, n), now).is_ok());
        }
        assert!(all.begin(push(1, 99), now).is_err(), "at once");
        assert!(all.begin(push(2, 1), now).is_ok(), "another computer's");
        // One that begins them again and again fills the window's Activity.
        all.on.clear();
        for n in MOST..STARTS {
            assert!(all.begin(push(1, 100 + n as u128), now).is_ok());
        }
        all.on.clear();
        assert!(all.begin(push(1, 200), now).is_err(), "in a minute");
        assert!(all.begin(push(1, 200), now + MINUTE).is_ok());
    }
}
