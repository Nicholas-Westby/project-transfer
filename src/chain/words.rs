//! How a chain reads: when a step runs, and how often, in words that need
//! no explaining where they stand.

use super::{Item, MAX_TIMES, Repeat, Until, When};
use crate::units::count;

/// What stands before a step in its group, as its condition calls it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Before {
    Steps,
    Groups,
    Both,
}

impl Before {
    pub fn of<C>(earlier: &[Item<C>]) -> Before {
        let groups = earlier.iter().filter(|i| i.is_group()).count();
        match groups {
            0 => Before::Steps,
            n if n == earlier.len() => Before::Groups,
            _ => Before::Both,
        }
    }
}

impl When {
    /// In the order a person is asked to choose from.
    pub const ALL: [When; 5] = [
        When::AllPassed,
        When::Success,
        When::Failure,
        When::AnyFailed,
        When::Always,
    ];

    /// "If all earlier steps passed". `in_group` for a step in a group,
    /// whose condition looks no further than that group.
    pub fn said(self, before: Before, in_group: bool) -> String {
        let (one, all) = match before {
            Before::Steps => ("step", "steps"),
            Before::Groups => ("group", "groups"),
            Before::Both => ("step or group", "steps and groups"),
        };
        let here = match in_group {
            true => " in this group",
            false => "",
        };
        match self {
            When::Always => "Always".into(),
            When::AllPassed => format!("If all earlier {all}{here} passed"),
            When::AnyFailed => format!("If any earlier {one}{here} failed"),
            // The last to run is in the same group: its first always runs.
            When::Success => format!("If the last {one} passed"),
            When::Failure => format!("If the last {one} failed"),
        }
    }

    /// What choosing it does, for someone who is choosing.
    pub fn note(self) -> &'static str {
        match self {
            When::AllPassed => "The usual choice: nothing more runs once something failed.",
            When::Success => {
                "Looks only at what ran last, so it also runs after a failure that was put right."
            }
            When::Failure => "Runs right after a failure, to put it right or report it.",
            When::AnyFailed => "Runs once something failed, such as to clean up.",
            When::Always => "Runs whatever happened before it.",
        }
    }

    /// As the control API has it.
    pub fn word(self) -> &'static str {
        match self {
            When::Always => "always",
            When::AllPassed => "all_passed",
            When::AnyFailed => "any_failed",
            When::Success => "last_passed",
            When::Failure => "last_failed",
        }
    }
}

impl Until {
    pub const ALL: [Until; 3] = [Until::Passes, Until::Fails, Until::Count];

    /// As the control API has it.
    pub fn word(self) -> &'static str {
        match self {
            Until::Passes => "passes",
            Until::Fails => "fails",
            Until::Count => "count",
        }
    }
}

impl Repeat {
    /// What a person starts from once they choose how a step repeats.
    pub fn new(until: Until) -> Repeat {
        let (times, wait_s) = match until {
            Until::Passes => (5, 10),
            Until::Fails => (20, 0),
            Until::Count => (3, 0),
        };
        Repeat {
            until,
            times,
            wait_s,
        }
    }

    /// "Until it passes, up to 5 times, 10 seconds apart"
    pub fn said(self) -> String {
        let n = self.times.min(MAX_TIMES) as usize;
        let times = match self.until {
            Until::Passes => format!("Until it passes, up to {} times", count(n)),
            Until::Fails => format!("Until it fails, up to {} times", count(n)),
            Until::Count => format!("{} times", count(n)),
        };
        match self.wait_s {
            0 => times,
            s => format!("{times}, {} apart", seconds(s)),
        }
    }

    /// Which time it is: "try 2 of at most 5", "2 of 3".
    pub fn pass(self, n: u32) -> String {
        match self.until {
            Until::Count => format!("{n} of {}", self.times),
            _ => format!("try {n} of at most {}", self.times),
        }
    }
}

/// The name of a command, with that of its project where a chain of
/// another one runs it: "Format · shared-tools".
pub fn titled(label: &str, from: Option<&str>) -> String {
    match from {
        Some(project) => format!("{label} · {project}"),
        None => label.into(),
    }
}

/// `text` as it starts a sentence.
pub fn capital(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A computer as it starts a sentence, given as "this computer" or by its
/// name, which stays as its user wrote it.
pub fn starting(computer: &str) -> String {
    match computer {
        "this computer" => capital(computer),
        name => name.to_string(),
    }
}

/// "1 second", "90 seconds".
pub fn seconds(n: u32) -> String {
    match n {
        1 => "1 second".into(),
        n => format!("{} seconds", count(n as usize)),
    }
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
