//! How many proposals one computer can bring to this one: one waiting at a
//! time, and so many an hour, so that a program that goes wrong can't fill
//! the window with them or chime all day.

use super::{ASK_AGAIN_SECS, HOUR_MS, PER_HOUR, ProposalId, Received};
use crate::model::InstanceId;

/// Why a computer's proposal isn't taken in now, and when one may be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Later {
    /// Its proposal `id` still waits for this computer's user, who may
    /// take any time: `retry_after_s` is how soon to ask about it again.
    Waiting { id: ProposalId, retry_after_s: u64 },
    /// It made `PER_HOUR` in the last hour; the oldest of them is an hour
    /// old in `retry_after_s`.
    Hourly { retry_after_s: u64 },
}

impl Later {
    pub fn retry_after_s(&self) -> u64 {
        match self {
            Later::Waiting { retry_after_s, .. } | Later::Hourly { retry_after_s } => {
                *retry_after_s
            }
        }
    }

    /// What the program hears, with `me` the name of this computer.
    pub fn reason(&self, me: &str) -> String {
        match self {
            Later::Waiting { id, .. } => format!(
                "A proposal from this computer, {id}, still waits for {me}'s user, and one \
                 waits at a time. Wait until they decide it, or withdraw it, then propose \
                 again. GET /v1/proposals/{id} says where it stands."
            ),
            Later::Hourly { retry_after_s } => format!(
                "{me} takes at most {PER_HOUR} proposals an hour from one computer, and \
                 this one made {PER_HOUR} in the last hour. Propose again in {}.",
                in_words(*retry_after_s)
            ),
        }
    }
}

/// "1 minute", "12 minutes", "40 seconds": never sooner than it is.
fn in_words(seconds: u64) -> String {
    match seconds {
        1 => "1 second".into(),
        0..=59 => format!("{seconds} seconds"),
        60 => "1 minute".into(),
        _ => format!("{} minutes", seconds.div_ceil(60)),
    }
}

/// Whether one more proposal from `from` can be taken in at `now_ms`,
/// with `received` what this computer took in and still remembers.
pub fn room(received: &[Received], from: InstanceId, now_ms: i64) -> Result<(), Later> {
    let theirs = received.iter().filter(|r| r.from == from);
    if let Some(waits) = theirs.clone().find(|r| r.waiting()) {
        return Err(Later::Waiting {
            id: waits.id,
            retry_after_s: ASK_AGAIN_SECS,
        });
    }
    let since = now_ms - HOUR_MS;
    let mut lately: Vec<i64> = theirs.map(|r| r.at_ms).filter(|at| *at > since).collect();
    if lately.len() < PER_HOUR {
        return Ok(());
    }
    lately.sort_unstable();
    // Once enough of them are an hour old, there is room for one more.
    let frees = lately[lately.len() - PER_HOUR] + HOUR_MS;
    let wait_ms = (frees - now_ms).max(1000);
    Err(Later::Hourly {
        retry_after_s: u64::try_from(wait_ms).unwrap_or(0).div_ceil(1000),
    })
}

#[cfg(test)]
#[path = "limits_tests.rs"]
mod tests;
