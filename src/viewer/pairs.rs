//! Which lines of a block that changed face each other: the ones most
//! alike, in their order. By their place alone, one line added on top would
//! have every line under it face a stranger.

use super::within::{Words, letter};
use similar::{Algorithm, DiffOp, capture_diff_slices_deadline};
use std::time::Instant;

/// Two lines are one that changed if they share this much of their words,
/// in hundredths.
const ALIKE: usize = 40;
/// What comparing each line with each may take, in bytes looked at.
const WORK: usize = 6_000_000;

/// A line's words, each with its length, in the order of their numbers.
type Bag = Vec<(u32, usize)>;

/// The pairs of `old` and `new` lines that face each other, in order. Past
/// `by` they do as they come: a file can have thousands of such blocks.
pub fn pairs<'a>(
    old: &[&'a str],
    new: &[&'a str],
    words: &mut Words<'a>,
    by: Instant,
) -> Vec<(usize, usize)> {
    if old.len() == 1 && new.len() == 1 {
        return vec![(0, 0)];
    }
    if Instant::now() >= by {
        return Vec::new();
    }
    let bytes = |all: &[&str]| all.iter().map(|l| l.len() + 1).sum::<usize>();
    let work = bytes(old).saturating_mul(new.len()) + bytes(new).saturating_mul(old.len());
    if work > WORK {
        return by_start(old, new, words, by);
    }
    let mut bags = |all: &[&'a str]| all.iter().map(|l| bag(l, words)).collect::<Vec<_>>();
    let (a, b) = (bags(old), bags(new));
    most_alike(&a, &b)
}

fn bag<'a>(line: &'a str, words: &mut Words<'a>) -> Bag {
    let all = words.of(line, 0, line.len());
    let ends = all.iter().skip(1).map(|w| w.at).chain([line.len()]);
    let sized = all.iter().zip(ends);
    let mut bag: Bag = sized
        .filter(|(w, _)| line[w.at..].starts_with(letter))
        .map(|(w, end)| (w.id, end - w.at))
        .collect();
    // Of a line without any, such as `});`, its signs say what it is.
    if bag.is_empty() {
        let signs = all
            .iter()
            .filter(|w| !line[w.at..].starts_with([' ', '\t']));
        bag = signs.map(|w| (w.id, 1)).collect();
    }
    bag.sort_unstable();
    bag
}

/// How much the two share, if that is enough for them to be one line.
fn shared(a: &Bag, b: &Bag) -> Option<usize> {
    let (mut i, mut j, mut both) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].0.cmp(&b[j].0) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                both += a[i].1;
                (i, j) = (i + 1, j + 1);
            }
        }
    }
    let all: usize = a.iter().chain(b).map(|w| w.1).sum();
    (both > 0 && 200 * both >= ALIKE * all).then_some(both)
}

/// The pairs, in order, that together share the most.
fn most_alike(a: &[Bag], b: &[Bag]) -> Vec<(usize, usize)> {
    let wide = b.len() + 1;
    // What the lines from `i` and from `j` on can share at most.
    let mut best = vec![0; (a.len() + 1) * wide];
    let mut pair = vec![None; a.len() * b.len()];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            let one = shared(&a[i], &b[j]);
            pair[i * b.len() + j] = one;
            let both = one.map_or(0, |n| n + best[(i + 1) * wide + j + 1]);
            let without = best[(i + 1) * wide + j].max(best[i * wide + j + 1]);
            best[i * wide + j] = both.max(without);
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < a.len() && j < b.len() {
        let now = best[i * wide + j];
        if pair[i * b.len() + j].is_some_and(|n| n + best[(i + 1) * wide + j + 1] == now) {
            out.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if best[(i + 1) * wide + j] == now {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// For blocks too long to compare each line with each: lines that start
/// alike are a pair, as rows of a table and settings by name do.
fn by_start<'a>(
    old: &[&'a str],
    new: &[&'a str],
    words: &mut Words<'a>,
    by: Instant,
) -> Vec<(usize, usize)> {
    if old.len() == new.len() {
        return (0..old.len()).map(|i| (i, i)).collect();
    }
    let mut starts = |all: &[&'a str]| {
        let start = |l: &&'a str| {
            let from = l.find(letter).unwrap_or(0);
            let end = l[from..].find(|c| !letter(c)).map_or(l.len(), |n| from + n);
            words.number(&l[from..end])
        };
        all.iter().map(start).collect::<Vec<_>>()
    };
    let (a, b) = (starts(old), starts(new));
    let ops = capture_diff_slices_deadline(Algorithm::Myers, &a, &b, Some(by));
    let same = ops.into_iter().filter_map(|op| match op {
        DiffOp::Equal {
            old_index,
            new_index,
            len,
        } => Some((0..len).map(move |k| (old_index + k, new_index + k))),
        _ => None,
    });
    same.flatten().collect()
}

#[cfg(test)]
#[path = "pairs_tests.rs"]
mod tests;
