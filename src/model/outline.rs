//! Groups inside groups: the ones that a project's commands are in, and
//! the ones of the project list. A list of them stays flat, in the order
//! it shows, and each says how deep it is. It is in the nearest one before
//! it that is less deep. A version from before reads the same groups, all
//! beside each other, and saves them so. Two of one name, each in another
//! group, are then beside each other too (`mend`), and it refuses a backup
//! that has such a pair.

use std::collections::HashSet;

/// What stands between the names of two groups, the outer one first, where
/// one line names both.
pub const INTO: &str = " > ";

/// How many levels there can be. Past these, a narrow window has no room
/// left for the names.
pub const LEVELS: usize = 5;

pub trait Nested {
    fn name(&self) -> &str;
    fn set_name(&mut self, name: String);
    /// 0 for one that is in no other.
    fn depth(&self) -> usize;
    fn set_depth(&mut self, depth: usize);
}

/// Where the ones in `i` end, whatever level of it they are on.
pub fn end<T: Nested>(all: &[T], i: usize) -> usize {
    let inside = |g: &&T| g.depth() > all[i].depth();
    i + 1 + all[i + 1..].iter().take_while(inside).count()
}

/// The one that `i` is in.
pub fn parent<T: Nested>(all: &[T], i: usize) -> Option<usize> {
    all[..i].iter().rposition(|g| g.depth() < all[i].depth())
}

/// The ones right in `parent`, or the ones in no other.
pub fn children<T: Nested>(all: &[T], parent: Option<usize>) -> Vec<usize> {
    let (from, to, depth) = match parent {
        Some(i) => (i + 1, end(all, i), all[i].depth() + 1),
        None => (0, all.len(), 0),
    };
    (from..to).filter(|i| all[*i].depth() == depth).collect()
}

/// `i` and the ones it is in, from the outermost.
pub fn path<T: Nested>(all: &[T], i: usize) -> Vec<usize> {
    let mut path = vec![i];
    while let Some(up) = parent(all, path[path.len() - 1]) {
        path.push(up);
    }
    path.reverse();
    path
}

/// The names on the way to `i`, from the outermost: `Build > Release`.
pub fn full_name<T: Nested>(all: &[T], i: usize) -> String {
    let names: Vec<_> = path(all, i).into_iter().map(|i| all[i].name()).collect();
    names.join(INTO)
}

/// Whether `i`, with all that is in it, can go into `to`, or into none.
pub fn fits<T: Nested>(all: &[T], i: usize, to: Option<usize>) -> bool {
    let block = i..end(all, i);
    let below = block.clone().map(|n| all[n].depth()).max().unwrap_or(0) - all[i].depth();
    let depth = to.map_or(0, |to| all[to].depth() + 1);
    !to.is_some_and(|to| block.contains(&to)) && depth + below < LEVELS
}

/// Puts `i`, with all that is in it, last into `to`, or last of all.
/// Returns where it is then, or None where it doesn't fit there.
pub fn put<T: Nested>(all: &mut Vec<T>, i: usize, to: Option<usize>) -> Option<usize> {
    if !fits(all, i, to) {
        return None;
    }
    let depth = to.map_or(0, |to| all[to].depth() + 1);
    let at = to.map_or(all.len(), |to| end(all, to));
    let block = take(all, i, depth);
    let at = if at > i { at - block.len() } else { at };
    all.splice(at..at, block);
    Some(at)
}

/// Gives `i` the place `n` among the ones beside it, counted from 0, and
/// the last one for any past them. Returns where it is then.
pub fn reorder<T: Nested>(all: &mut Vec<T>, i: usize, n: usize) -> usize {
    let up = parent(all, i);
    let depth = all[i].depth();
    let block = take(all, i, depth);
    let last = up.map_or(all.len(), |up| end(all, up));
    let at = children(all, up).get(n).copied().unwrap_or(last);
    all.splice(at..at, block);
    at
}

/// Takes `i` out. What was in it takes its place, a level up: one that is
/// called as another there gets a number after its name.
pub fn remove<T: Nested>(all: &mut Vec<T>, i: usize) -> T {
    let last = end(all, i) - 1;
    let up = parent(all, i);
    let gone = all.remove(i);
    for g in &mut all[i..last] {
        g.set_depth(g.depth() - 1);
    }
    let beside = children(all, up);
    for n in beside.iter().filter(|n| (i..last).contains(n)) {
        number(all, *n, &beside);
    }
    gone
}

/// Gives `i` a number after its name where another one of `beside` is
/// called the same.
fn number<T: Nested>(all: &mut [T], i: usize, beside: &[usize]) {
    let others = beside.iter().filter(|o| **o != i);
    let taken = |name: &str| others.clone().any(|o| same(all[*o].name(), name));
    if !taken(all[i].name()) {
        return;
    }
    // A name is 60 characters at most, with the number too.
    let start: String = all[i].name().chars().take(55).collect();
    let mut numbered = (2..).map(|n| format!("{} {n}", start.trim_end()));
    if let Some(name) = numbered.find(|name| !taken(name)) {
        all[i].set_name(name);
    }
}

/// What a name is compared by.
pub fn known_by(name: &str) -> String {
    crate::plain::caseless(name.trim())
}

/// Whether two names read as one.
pub fn same(a: &str, b: &str) -> bool {
    known_by(a) == known_by(b)
}

/// `i` and all that is in it, taken out to go in at `depth`.
fn take<T: Nested>(all: &mut Vec<T>, i: usize, depth: usize) -> Vec<T> {
    let was = all[i].depth();
    let last = end(all, i);
    let mut block: Vec<T> = all.drain(i..last).collect();
    for g in &mut block {
        g.set_depth(g.depth() - was + depth);
    }
    block
}

/// What a way to a group is compared by, whatever room its names have
/// around the sign between them.
pub fn known_by_way(full: &str) -> String {
    let names: Vec<_> = full.split(INTO.trim()).map(known_by).collect();
    names.join(INTO)
}

/// Makes a list from a file, which anything may have written, one that the
/// rest here can read: `settle`, and no two beside each other of one name.
/// The first keeps its name.
pub fn mend<T: Nested>(all: &mut [T]) {
    settle(all);
    let mut seen = HashSet::new();
    for i in 0..all.len() {
        let up = parent(all, i);
        if !seen.insert((up, known_by(all[i].name()))) {
            number(all, i, &children(all, up));
            seen.insert((up, known_by(all[i].name())));
        }
    }
}

/// Leaves none more than a level deeper than the one before it.
pub fn settle<T: Nested>(all: &mut [T]) {
    let mut most = 0;
    for g in all {
        let depth = g.depth().min(most);
        if depth != g.depth() {
            g.set_depth(depth);
        }
        most = (depth + 1).min(LEVELS - 1);
    }
}

#[cfg(test)]
#[path = "outline_tests.rs"]
mod tests;
