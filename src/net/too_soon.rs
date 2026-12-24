//! A run that its rate limit turned away: what the computer that keeps the
//! limit sends, and what the one that asked makes of it.

use crate::units;
use std::fmt;
use std::time::Duration;

const WHY: &str = " did not run because of its rate limit. Try again in ";

/// The computer asked refused the run because the command's last start
/// is too recent. Nothing is wrong on either computer, and nothing ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TooSoon {
    /// How long until it runs again, as that computer says.
    pub wait: Duration,
    /// Its own words for it, which name the command as it is called there.
    said: String,
}

impl TooSoon {
    /// What the computer that asked is sent, and what its own user reads.
    /// `read` goes by these words: leave them as they are.
    pub fn sent(label: &str, wait: Duration) -> String {
        format!("`{label}`{WHY}{}.", units::run_clock(wait))
    }

    /// Whether a refusal is one of these, and for how long. The words are
    /// the other computer's to choose, so this is no more than its say: it
    /// decides only what the refusal reads as here, and a time that this
    /// version wouldn't write is no time at all.
    pub fn read(refusal: &str) -> Option<TooSoon> {
        let (name, time) = refusal.rsplit_once(WHY)?;
        let wait = seconds(time.strip_suffix('.')?)?;
        let named = name.len() > 2 && name.starts_with('`') && name.ends_with('`');
        (named && Self::sent(&name[1..name.len() - 1], wait) == refusal).then(|| TooSoon {
            wait,
            said: refusal.into(),
        })
    }

    /// The same for the user who asked, of the command as they know it.
    pub fn said(&self, command: &str, peer: &str) -> String {
        format!(
            "{command} did not run on {peer} because of its rate limit there. Try again in {}.",
            units::run_clock(self.wait)
        )
    }
}

/// A time as `units::run_clock` writes it: "25s", "5m0s", "1h0m5s".
fn seconds(time: &str) -> Option<Duration> {
    let mut total = 0u64;
    let mut rest = time;
    for (unit, each) in [('h', 3600), ('m', 60), ('s', 1)] {
        if let Some((n, after)) = rest.split_once(unit) {
            let n: u64 = n.parse().ok()?;
            total = total.checked_add(n.checked_mul(each)?)?;
            rest = after;
        }
    }
    rest.is_empty().then(|| Duration::from_secs(total))
}

impl fmt::Display for TooSoon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.said)
    }
}

impl std::error::Error for TooSoon {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_one_computer_sends_the_other_reads() {
        for secs in [1, 14, 59, 60, 3599, 3600, 86_400, u64::from(u32::MAX)] {
            let wait = Duration::from_secs(secs);
            let sent = TooSoon::sent("Limited", wait);
            let read = TooSoon::read(&sent).unwrap();
            assert_eq!((read.wait, read.to_string()), (wait, sent));
        }
        let read = TooSoon::read(&TooSoon::sent("Limited", Duration::from_secs(74))).unwrap();
        let refused = crate::net::refused(read.to_string());
        assert_eq!(crate::net::Place::of(&refused), crate::net::Place::Peer);
        assert_eq!(refused.downcast_ref::<TooSoon>(), Some(&read));
        assert_eq!(
            read.said("`Limited` in `orchard`", "Desk"),
            "`Limited` in `orchard` did not run on Desk because of its rate limit there. Try \
             again in 1m14s."
        );
    }

    #[test]
    fn any_other_refusal_is_none_of_these() {
        let sent = TooSoon::sent("Limited", Duration::from_secs(14));
        let no_name = sent.replace("`Limited`", "");
        for other in [
            "The host declined this request.",
            "",
            &no_name,
            &sent.replace("14s", "14"),
            &sent.replace("14s", "-14s"),
            &sent.replace("14s", "+14s"),
            &sent.replace("14s", "0m14s"),
            &sent.replace("14s", "14s5m"),
            &sent.replace("14s", "99999999999999999999s"),
            &sent.replace("14s", "5124095576030432h0m0s"),
            &format!("{sent} And more."),
            &sent[..sent.len() - 1],
        ] {
            assert_eq!(TooSoon::read(other), None, "{other}");
        }
    }
}
