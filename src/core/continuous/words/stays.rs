//! What is said of files that a pass leaves as they are on each computer.

use super::names;
use crate::core::continuous::facts::{Facts, What};
use crate::model::Direction;

/// Files that both computers changed.
pub(in crate::core::continuous) fn clash(all: &[String]) -> String {
    let (it, stays) = match all.len() {
        1 => ("it", "stays"),
        _ => ("they", "stay"),
    };
    format!(
        "{} changed on both computers, so {it} {stays} as {} on each. Choose on the project's \
         page which copy to keep.",
        names(all.iter().map(|s| &**s)),
        if all.len() == 1 { "it is" } else { "they are" },
    )
}

/// Files that the receiving computer alone changed.
pub(in crate::core::continuous) fn left(w: &What, f: &Facts, all: &[String]) -> String {
    let (it, stays) = match all.len() {
        1 => ("it", "stays"),
        _ => ("they", "stay"),
    };
    let (there, does) = match w.direction {
        Direction::Push => (f.peer.as_str(), "Pull"),
        Direction::Pull => ("this computer", "Push"),
    };
    format!(
        "{} changed on {there}, so {it} {stays} there as {}. {does} the project to bring {} over.",
        names(all.iter().map(|s| &**s)),
        if all.len() == 1 { "it is" } else { "they are" },
        if all.len() == 1 { "it" } else { "them" },
    )
}

/// Files that the receiving computer's user removed.
pub(in crate::core::continuous) fn removed(w: &What, f: &Facts, all: &[String]) -> String {
    let (was, it, does, them) = match all.len() {
        1 => ("was", "it", "doesn't", "it"),
        _ => ("were", "they", "don't", "them"),
    };
    let names = names(all.iter().map(|s| &**s));
    let peer = &f.peer;
    match w.direction {
        Direction::Push => format!(
            "{names} {was} removed on {peer}, so {it} {does} go there again. Pull the project to \
             remove {them} here too."
        ),
        Direction::Pull => format!(
            "{names} {was} removed on this computer, so {it} {does} come back. Push the project \
             to remove {them} on {peer} too."
        ),
    }
}
