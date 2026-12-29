//! What there is to go through where two copies differ. Neighbouring lines
//! that differ are one difference, and in a long line each change far from
//! the others is one.

use super::rows::Row;
use super::text::{Text, cut_at};
use super::within::Stretch;
use std::ops::Range;

/// How much of a line stays the same, in bytes, between two changes that
/// are differences of their own. In a narrow window that is a few rows.
const APART: usize = 100;

/// One difference between two copies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    /// The rows it is on.
    pub rows: Range<usize>,
    /// Which stretches of its one row it is, if the others there are far
    /// from it.
    pub within: Option<Range<usize>>,
}

impl Difference {
    /// Whether it starts past where the lines of `texts` are cut that have
    /// one row each: these show nothing of it.
    pub(super) fn is_past_cut(
        &self,
        texts: [&Text; 2],
        rows: &[Row],
        within: &[Box<[Stretch]>],
    ) -> bool {
        self.rows.clone().all(|n| {
            let its = match &self.within {
                Some(some) => &within[n][some.clone()],
                None => &within[n],
            };
            let lines = [rows[n].left, rows[n].right];
            its.first().is_some_and(|first| {
                (0..2).any(|i| {
                    let line = lines[i].map_or("", |l| texts[i].line(l));
                    cut_at(line).is_some_and(|cut| cut <= first[i].start)
                })
            })
        })
    }
}

/// The differences between two copies lined up by `rows`, in order.
/// `within` has the stretches of each row.
pub fn differences(rows: &[Row], within: &[Box<[Stretch]>]) -> Vec<Difference> {
    let mut all: Vec<Difference> = Vec::new();
    for i in (0..rows.len()).filter(|&i| rows[i].differs) {
        let groups = groups(within.get(i).map_or(&[], |w| w));
        if groups.len() > 1 {
            all.extend(groups.into_iter().map(|group| Difference {
                rows: i..i + 1,
                within: Some(group),
            }));
            continue;
        }
        match all.last_mut() {
            Some(last) if last.rows.end == i && last.within.is_none() => last.rows.end = i + 1,
            _ => all.push(Difference {
                rows: i..i + 1,
                within: None,
            }),
        }
    }
    all
}

/// The stretches of a line that are near each other.
fn groups(all: &[Stretch]) -> Vec<Range<usize>> {
    let mut groups: Vec<Range<usize>> = Vec::new();
    for (n, s) in all.iter().enumerate() {
        match groups.last_mut() {
            Some(last) if s[0].start - all[n - 1][0].end <= APART => last.end = n + 1,
            _ => groups.push(n..n + 1),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(n: usize, differs: bool) -> Row {
        Row {
            left: Some(n),
            right: Some(n),
            differs,
        }
    }

    fn some(rows: Range<usize>, within: Option<Range<usize>>) -> Difference {
        Difference { rows, within }
    }

    #[test]
    fn neighbouring_rows_that_differ_are_one_difference() {
        let rows: Vec<Row> = [false, true, true, false, true]
            .into_iter()
            .enumerate()
            .map(|(n, differs)| row(n, differs))
            .collect();
        let found = differences(&rows, &vec![Box::default(); 5]);
        assert_eq!(found, [some(1..3, None), some(4..5, None)]);
    }

    #[test]
    fn changes_far_apart_in_one_line_are_differences_of_their_own() {
        let rows = [row(0, true), row(1, true), row(2, true)];
        let at = |n: usize| [n..n + 2, n..n + 2];
        // The second and the third are near each other.
        let long = vec![at(0), at(400), at(440), at(900)];
        let within = [vec![at(3)].into(), long.into(), vec![at(5)].into()];
        let of = |stretches| some(1..2, Some(stretches));
        assert_eq!(
            differences(&rows, &within),
            [
                some(0..1, None),
                of(0..1),
                of(1..3),
                of(3..4),
                some(2..3, None)
            ]
        );
    }
}
