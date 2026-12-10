//! The time a pairing waits for this computer's user, which they can make
//! longer as often as they like.

use super::{Core, lock};
use crate::net::{CANCELLED, Deadline};
use crate::transfer::projects::now_ms;

/// When `d` ends, by the wall clock the window counts down by.
pub(super) fn answer_by(d: &Deadline) -> Option<i64> {
    let left = i64::try_from(d.left().as_millis()).unwrap_or(i64::MAX);
    Some(now_ms().saturating_add(left))
}

impl Core {
    /// Gives this computer's user more time to answer the pairing that is
    /// waiting for them, the one they were asked or the one they started.
    pub(super) fn more_pair_time(&self) {
        let asked = lock(&self.incoming).as_ref().map(|i| i.deadline.clone());
        if let Some(d) = asked {
            d.extend();
            self.ui.update(|s| {
                if let Some(p) = &mut s.pair_prompt {
                    p.answer_by_ms = answer_by(&d);
                }
            });
        }
        let started = lock(&self.outgoing).as_ref().map(|o| o.deadline.clone());
        if let Some(d) = started {
            d.extend();
            self.ui.update(|s| {
                if let Some(p) = &mut s.pairing {
                    p.answer_by_ms = answer_by(&d);
                }
            });
        }
    }
}

/// Why the pairing this computer started stopped, as its user reads it:
/// when their own time to check the code ran out, not that they cancelled.
pub(super) fn why_stopped(e: &anyhow::Error, ran_out: bool) -> String {
    let why = format!("{e:#}");
    if ran_out && why == CANCELLED {
        return "Nobody checked the code here in time. Nothing was saved on either computer. \
                Pair again to try once more."
            .into();
    }
    why
}

#[cfg(test)]
mod tests {
    use super::why_stopped;
    use crate::net::CANCELLED;

    #[test]
    fn a_code_nobody_checked_in_time_is_not_said_to_be_cancelled() {
        let e = anyhow::anyhow!(CANCELLED);
        let why = why_stopped(&e, true);
        assert!(!why.contains("You cancelled"), "{why}");
        assert!(why.contains("in time"), "{why}");
        assert!(why.contains("Nothing was saved"), "{why}");
        assert_eq!(why_stopped(&e, false), CANCELLED);
        let other = anyhow::anyhow!("Mini Brisk Lynx stopped pairing.");
        assert_eq!(
            why_stopped(&other, true),
            "Mini Brisk Lynx stopped pairing."
        );
    }
}
