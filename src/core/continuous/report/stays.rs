//! What a pass couldn't bring over or left alone, file by file. Each is
//! told once, and again only once it was in order in between.

use super::super::facts::Facts;
use super::super::state::Ongoing;
use super::super::words;
use super::Report;
use crate::model::Direction;
use crate::transfer::LeftOut;
use crate::transfer::changed::Edit;
use crate::transfer::continuous::{Passed, Unheld};
use crate::transfer::listed::Listed;
use std::collections::{HashMap, HashSet};

/// How many of `n` files get a line of their own: most of them have to do
/// with one line, but a last one would take the room of its own.
fn told(n: usize) -> usize {
    if n > 4 { 3 } else { n }
}

impl Report {
    /// Folders that nothing goes of, each once for as long as it stays so.
    pub(super) fn left_out(&mut self, p: &Passed) {
        let out = |o: &LeftOut| (o.name.clone(), words::left_out(o));
        let now: Vec<_> = p.left_out.iter().map(out).collect();
        for (_, said) in now.iter().filter(|o| !self.left_out.contains(*o)) {
            self.line(true, said);
        }
        self.left_out = now.into_iter().collect();
    }

    /// Those of them that a pass brings in line again. Its user can also have
    /// taken one out of the project.
    pub(super) fn goes_again(&self, p: &Passed) {
        let out = |name: &String| self.left_out.iter().any(|(o, _)| o == name);
        for name in p.covers.iter().filter(|name| out(name)) {
            self.line(false, &words::goes_again(name));
        }
    }

    /// Says of each file that couldn't go why, once for each reason. What
    /// fails for the first time may only have been open somewhere just
    /// then, or gone again before it was read. It counts once the next pass,
    /// which is soon, can't move it either.
    pub(super) fn failed(&mut self, f: &Facts, p: &Passed) {
        let before = std::mem::take(&mut self.failed);
        let mut now = HashMap::new();
        let mut new = Vec::new();
        let several = p.listing.folders.len() > 1;
        for failure in &p.summary.failures {
            let path = format!("{}\n{}", failure.folder, failure.rel);
            let name = match several {
                true => format!("{}/{}", failure.folder, failure.rel),
                false => failure.rel.clone(),
            };
            self.failed.insert(path.clone(), name.clone());
            if !before.contains_key(&path) {
                continue;
            }
            if self.stuck.get(&path) != Some(&failure.why) {
                new.push((name, failure));
            }
            now.insert(path, failure.why.clone());
        }
        // Whatever isn't in the way any more went by now, or is gone.
        self.stuck = now;
        let (first, more) = new.split_at(told(new.len()));
        for (name, failure) in first {
            self.line(true, &words::stuck(&self.what, f, name, failure));
        }
        if !more.is_empty() {
            let more = words::files(more.len() as u64);
            self.line(
                true,
                &format!("{more} besides couldn't go either and are tried again."),
            );
        }
    }

    /// Says of each file that stays as it is on both why, once. Returns how
    /// many do.
    pub(super) fn stays(&mut self, f: &Facts, p: &Passed) -> u64 {
        let folder = |l: &Listed| {
            let mut all = p.listing.folders.iter();
            let at = all.find(|(id, _)| *id == l.folder);
            at.map(|(_, name)| name.clone()).unwrap_or_default()
        };
        let at = |l: &Listed| (folder(l), l.rel.clone());
        let path = |l: &Listed| match p.listing.place(l.folder) {
            Some(name) => format!("{name}/{}", l.rel),
            None => l.rel.clone(),
        };
        let clashes: HashSet<_> = p.clashes.iter().map(at).collect();
        let back = self.comes_back();
        let all = p.left.iter().filter(|l| !back || clashes.contains(&at(l)));
        let all: Vec<&Listed> = all.collect();
        let (mut both, mut gone, mut other) = (Vec::new(), Vec::new(), Vec::new());
        for l in all.iter().filter(|l| !self.left.contains(&at(l))) {
            match l.edit {
                _ if clashes.contains(&at(l)) => both.push(path(l)),
                Edit::Removed => gone.push(path(l)),
                Edit::Added | Edit::Changed => other.push(path(l)),
            }
        }
        gone.sort();
        other.sort();
        if !both.is_empty() {
            self.line(true, &words::clash(&both));
        }
        if !gone.is_empty() {
            self.line(true, &words::removed(&self.what, f, &gone));
        }
        if !other.is_empty() {
            self.line(true, &words::left(&self.what, f, &other));
        }
        // Nobody looked at those of a folder that is left out.
        let out = |name: &String| p.left_out.iter().any(|o| o.name == *name);
        self.left.retain(|(folder, _)| out(folder));
        self.left.extend(all.iter().map(|l| at(l)));
        all.len() as u64
    }

    /// Says of each name that one of the disks can't hold why it stays where
    /// it is, once for as long as this is on.
    pub(super) fn unheld(&mut self, f: &Facts, p: &Passed) {
        // Another one that is on says it of what the other computer has.
        let twice = self.comes_back();
        let of = |sent: bool| p.unheld.iter().filter(move |u| u.sent == sent);
        for sent in [true, false] {
            if !sent && twice {
                continue;
            }
            let new: Vec<&Unheld> = of(sent)
                .filter(|u| self.unheld.insert(u.path.clone()))
                .collect();
            let (first, more) = new.split_at(told(new.len()));
            for name in first {
                self.line(true, &words::unheld(&self.what, f, name));
            }
            if !more.is_empty() {
                let more = words::more_unheld(&self.what, f, more.len(), sent);
                self.line(true, &more);
            }
        }
    }

    /// Whether another one is on that brings what the receiving computer
    /// alone changed the other way, so that nobody has to.
    fn comes_back(&self) -> bool {
        let s = self.ui.lock();
        let of = |o: &&Ongoing| (o.project, o.peer) == (self.what.project, self.what.peer);
        let mut on = s.continuous.iter().filter(of);
        on.any(|o| o.to_here() != (self.what.direction == Direction::Pull))
    }
}

#[cfg(test)]
#[path = "stays_tests.rs"]
mod tests;
