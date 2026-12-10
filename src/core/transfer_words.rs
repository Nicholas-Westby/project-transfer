//! The sentences for a finished or failed transfer, apart from the code
//! that runs one.

use super::net_events::files_word;
use crate::model::Direction;
use crate::transfer::Summary;

pub(super) fn verb(d: Direction, past: bool) -> &'static str {
    match (d, past) {
        (Direction::Push, false) => "push",
        (Direction::Pull, false) => "pull",
        (Direction::Push, true) => "Pushed",
        (Direction::Pull, true) => "Pulled",
    }
}

/// "web", "web and api", "web, api and docs": names as a sentence lists them.
pub fn name_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// "Left 2 unticked files as they were.", once a transfer has left any.
pub fn left_unticked(n: u64) -> Option<String> {
    match n {
        0 => None,
        1 => Some("Left 1 unticked file as it was.".into()),
        n => Some(format!("Left {n} unticked files as they were.")),
    }
}

/// "Pushed 42 files to Desktop Swift Heron in 3.1 s."
pub(super) fn done_sentence(d: Direction, peer: &str, s: &Summary) -> String {
    let dir = match d {
        Direction::Push => "to",
        Direction::Pull => "from",
    };
    let mut text = format!(
        "{} {} {dir} {peer} in {}.",
        verb(d, true),
        files_word(s.files),
        crate::units::took(std::time::Duration::from_millis(s.took_ms))
    );
    if s.removed > 0 {
        text.push_str(&format!(
            " Removed {}.",
            match s.removed {
                1 => "1 item".to_string(),
                n => format!("{n} items"),
            }
        ));
    }
    if let Some(left) = left_unticked(s.unticked) {
        text.push(' ');
        text.push_str(&left);
    }
    if !s.failures.is_empty() {
        text.push_str(&format!(
            " {} could not be copied; open the log folder in Settings to see why.",
            s.failures.len()
        ));
    }
    text
}
