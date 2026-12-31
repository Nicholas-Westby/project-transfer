//! A folder on both computers, as a look for a pass found it.

use super::super::gone::{Gone, mostly, own};
use crate::manifest::{Entry, Manifest, Number};
use crate::model::Direction;
use crate::transfer::baseline::Baseline;
use std::collections::HashSet;

/// Where a folder is, and which one is there (`Manifest::number`).
pub(super) type Which = (String, Option<Number>);

/// One folder on both computers, as a look found it.
pub(in crate::transfer) struct Copies<'a> {
    pub(in crate::transfer) here: Option<&'a Manifest>,
    pub(in crate::transfer) there: Option<&'a Manifest>,
    /// Files whose content is the same although their times aren't.
    pub(in crate::transfer) same: &'a HashSet<String>,
    pub(in crate::transfer) direction: Direction,
    /// Whether they differ in more than those times.
    pub(in crate::transfer) differ: bool,
    /// Where this computer has it, and the other one.
    pub(in crate::transfer) places: [String; 2],
}

impl Copies<'_> {
    /// What `prints` makes of the entries of each, here and there.
    pub(super) fn prints<I: IntoIterator<Item = u64>>(
        &self,
        prints: impl Fn(&Entry) -> I,
    ) -> (HashSet<u64>, HashSet<u64>) {
        let of = |m: Option<&Manifest>| {
            let all = m.into_iter().flat_map(|m| &m.entries);
            all.flat_map(&prints).collect()
        };
        (of(self.here), of(self.there))
    }

    pub(super) fn ends(&self) -> (Option<&Manifest>, Option<&Manifest>) {
        match self.direction {
            Direction::Push => (self.here, self.there),
            Direction::Pull => (self.there, self.here),
        }
    }

    /// Which one the sending computer has, and where.
    pub(super) fn which(&self) -> Which {
        let [here, there] = &self.places;
        let place = match self.direction {
            Direction::Push => here,
            Direction::Pull => there,
        };
        let (from, _) = self.ends();
        (place.clone(), from.and_then(|m| m.number))
    }
}

/// Whose files are gone, where a pass has to leave the folder alone.
pub(super) fn gone(copies: &Copies, both: &Baseline, first: bool) -> Option<Gone> {
    let (Some(from), Some(to)) = copies.ends() else {
        return None;
    };
    let any = |m: &Manifest| m.entries.iter().any(own);
    match (any(from), any(to)) {
        (false, true) => Some(Gone::All),
        // With no record, it only waits for its first files.
        (true, false) => both.all().next().map(|_| Gone::There),
        (false, false) => None,
        (true, true) => mostly(from, to, both, first).then_some(Gone::Most),
    }
}
