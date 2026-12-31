//! Which folder a path leads to just now. A program or a person can put
//! another one in the place of a project's folder, and what the system tells
//! is of the one that was there.

use super::Place;
use crate::manifest::{Number, number};

/// What is in one of the places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Root {
    Nothing,
    /// With its number, which not every disk has for its folders.
    Folder(Option<Number>),
}

pub(super) fn roots(places: &[Place]) -> Vec<Root> {
    let at = |p: &Place| number(&p.root).map_or(Root::Nothing, Root::Folder);
    places.iter().map(at).collect()
}

/// What became of the folders in the places, the last of these that is so of
/// any of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Since {
    AsBefore,
    /// One isn't there any more.
    Gone,
    /// Another one is in the place of one, or the same one is back after it
    /// was away, as with a network drive: the system has to be asked anew.
    Another,
}

/// How it is `now` next to `before`, where what is gone is noted.
pub(super) fn since(before: &mut [Root], now: &[Root]) -> Since {
    let each = before.iter_mut().zip(now).map(|(before, now)| {
        let was = *before;
        if *now == Root::Nothing {
            *before = Root::Nothing;
        }
        match (was, *now) {
            (Root::Nothing, Root::Nothing) => Since::AsBefore,
            (_, Root::Nothing) => Since::Gone,
            (Root::Nothing, _) => Since::Another,
            (Root::Folder(Some(old)), Root::Folder(Some(new))) if old != new => Since::Another,
            _ => Since::AsBefore,
        }
    });
    each.max().unwrap_or(Since::AsBefore)
}
