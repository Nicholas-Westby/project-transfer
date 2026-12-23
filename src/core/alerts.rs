//! What tells this computer's user that something came for them: a sound,
//! and a mark on the window's icon while they use another window. Both come
//! as it does and not when the window next draws, which one that is
//! minimized, or covered on macOS, does only once it shows again.

use super::notifications::Limits;
use super::{Core, lock};
use crate::model::{AwaySounds, InstanceId, InstanceSettings, Sounds};
use crate::notifications::Kind;
use std::time::{Duration, Instant};

/// How long after a request to pair the next one makes no sound, and leaves
/// the icon alone, at first. It need not come from a computer this user
/// knows, and one that was declined can ask again at once, by another name.
const PAIRING_SOUND: Duration = Duration::from_secs(60);
const PAIRING_MARK: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Alert {
    Message(Kind),
    /// Commands a paired computer proposed.
    Proposal,
    /// A run for this computer to approve, which gives up in minutes.
    Approval(InstanceId),
    /// Another computer asks to pair, and waits for the answer.
    Pairing,
}

impl Alert {
    /// Whether it is lost or late if its user hears of it only once they
    /// come back to the window.
    fn urgent(self) -> bool {
        match self {
            Alert::Message(kind) => kind == Kind::Urgent,
            Alert::Proposal => false,
            Alert::Approval(_) | Alert::Pairing => true,
        }
    }

    /// Whether it asks something of its user, and not only tells them.
    fn asks(self) -> bool {
        self.urgent() || self == Alert::Proposal
    }
}

impl AwaySounds {
    fn lets(self, what: Alert) -> bool {
        match self {
            AwaySounds::All => true,
            AwaySounds::Urgent => what.urgent(),
            AwaySounds::Never => false,
        }
    }
}

/// Lets something through less and less often while it goes on: when it last
/// did, and how long it lets nothing through since.
#[derive(Default)]
struct Pace(Option<(Instant, Duration)>);

impl Pace {
    /// Whether it lets one more through at `now`, `first` after the first
    /// one at the soonest and then twice as long after each.
    fn admit(&mut self, now: Instant, first: Duration) -> bool {
        let gap = match self.0 {
            Some((then, gap)) if now.duration_since(then) < gap => return false,
            Some((_, gap)) => gap.saturating_mul(2),
            None => first,
        };
        self.0 = Some((now, gap));
        true
    }
}

/// What came lately of the requests that nothing else limits.
#[derive(Default)]
pub(super) struct Heard {
    approvals: Limits,
    approval_marks: Limits,
    pairing: Pace,
    pairing_marks: Pace,
}

impl Heard {
    /// Whether `what` may be heard once more at `now`.
    pub(super) fn sounds(&mut self, what: Alert, now: Instant) -> bool {
        match what {
            // Messages and proposals are held to a number as they come in.
            Alert::Message(_) | Alert::Proposal => true,
            Alert::Approval(from) => self.approvals.admit(from, now).is_ok(),
            Alert::Pairing => self.pairing.admit(now, PAIRING_SOUND),
        }
    }

    /// Whether `what` may mark the icon once more at `now`.
    pub(super) fn marks(&mut self, what: Alert, now: Instant) -> bool {
        match what {
            Alert::Message(_) | Alert::Proposal => true,
            Alert::Approval(from) => self.approval_marks.admit(from, now).is_ok(),
            Alert::Pairing => self.pairing_marks.admit(now, PAIRING_MARK),
        }
    }

    /// A pairing went through: whoever asks next is new.
    pub(super) fn paired(&mut self) {
        self.pairing = Pace::default();
        self.pairing_marks = Pace::default();
    }
}

impl Core {
    /// Tells this computer's user, whose settings are `me`, that `what`
    /// came. It never brings the window to the front.
    pub(super) fn alert(&self, me: &InstanceSettings, what: Alert) {
        let (away, now) = (self.ui.away(), Instant::now());
        if what.asks() && away && lock(&self.heard).marks(what, now) {
            self.ui.attention_if_away();
        }
        if me.sounds == Sounds::Muted
            || away && !me.away_sounds.lets(what)
            || !lock(&self.heard).sounds(what, now)
        {
            return;
        }
        match what {
            Alert::Message(kind) => self.speaker.notification(me.notifications.sound, kind),
            _ => self.speaker.chime(),
        }
    }
}
