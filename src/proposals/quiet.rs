//! How often the log says a proposal was turned away: at most once a
//! minute for each computer, with how many more came meanwhile, so that a
//! computer that sends proposal after proposal can't fill the log.

use crate::model::InstanceId;
use std::collections::HashMap;

/// How long after one line about a computer the next may come.
pub const MINUTE_MS: i64 = 60_000;

#[derive(Debug, Default)]
pub struct Quiet {
    /// For each computer: when its last line was, and how many were left
    /// out since.
    last: HashMap<InstanceId, (i64, usize)>,
}

impl Quiet {
    /// Whether a line about one more from `from` goes in the log at
    /// `now_ms`: Some with how many were left out since its last line.
    pub fn line(&mut self, from: InstanceId, now_ms: i64) -> Option<usize> {
        match self.last.get_mut(&from) {
            Some((at, left_out)) if now_ms - *at < MINUTE_MS => {
                *left_out += 1;
                None
            }
            _ => {
                let before = self.last.insert(from, (now_ms, 0));
                Some(before.map_or(0, |(_, left_out)| left_out))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn one_line_a_minute_for_each_computer_says_how_many_it_left_out() {
        let (laptop, desk) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let mut q = Quiet::default();
        assert_eq!(q.line(laptop, 0), Some(0));
        assert_eq!(q.line(laptop, 1_000), None);
        assert_eq!(q.line(laptop, 59_999), None);
        assert_eq!(q.line(desk, 2_000), Some(0), "each computer on its own");
        assert_eq!(q.line(laptop, 60_000), Some(2));
        assert_eq!(q.line(laptop, 61_000), None);
        assert_eq!(q.line(laptop, 200_000), Some(1));
    }
}
