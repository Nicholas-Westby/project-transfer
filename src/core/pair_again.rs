//! Computers paired by a version of the app that knew other keys. This one
//! can't tell them from anyone else, so it leaves them alone until they are
//! paired again, and says why.

use super::{Core, name_list};
use crate::model::Peer;

/// Why a computer paired before has to be paired again, after "because".
pub const NEW_KEYS: &str =
    "this version of Project Transfer tells computers apart by new, stronger keys";

/// The computer asked for has to be paired again first.
#[derive(Debug)]
pub(super) struct PairAgain(String);

impl PairAgain {
    pub(super) fn of(peer: &Peer) -> PairAgain {
        PairAgain(why(std::slice::from_ref(&peer.name)))
    }
}

impl std::fmt::Display for PairAgain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PairAgain {}

impl Core {
    /// At each start, as nothing else would until one is selected or used.
    pub(super) fn name_those_to_pair_again(&self) {
        let names: Vec<String> = {
            let s = self.ui.lock();
            let due = s.peers.iter().filter(|v| v.peer.must_pair_again());
            due.map(|v| v.peer.name.clone()).collect()
        };
        if !names.is_empty() {
            self.ui.warn(why(&names));
        }
    }
}

fn why(names: &[String]) -> String {
    let (have, them, each) = match names {
        [one] => ("has", one.as_str(), ""),
        _ => ("have", "them", " for each"),
    };
    format!(
        "{} {have} to be paired again, because {NEW_KEYS}. Update Project Transfer on {them} \
         too, then choose Pair again{each} under Manage paired computers.",
        name_list(names)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_who_why_and_what_to_do() {
        let names = |list: &[&str]| list.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(
            why(&names(&["Laptop"])),
            "Laptop has to be paired again, because this version of Project Transfer tells \
             computers apart by new, stronger keys. Update Project Transfer on Laptop too, then \
             choose Pair again under Manage paired computers."
        );
        assert_eq!(
            why(&names(&["Laptop", "Desk", "Mini"])),
            "Laptop, Desk and Mini have to be paired again, because this version of Project \
             Transfer tells computers apart by new, stronger keys. Update Project Transfer on \
             them too, then choose Pair again for each under Manage paired computers."
        );
    }
}
