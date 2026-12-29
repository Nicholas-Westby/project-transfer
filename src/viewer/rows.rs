//! Two copies of a text lined up row by row, so the same lines sit side
//! by side and a line only one copy has faces a gap.

use super::pairs::pairs;
use super::within::Words;
use similar::{Algorithm, DiffTag, capture_diff_slices_deadline};
use std::ops::Range;
use std::time::Instant;

/// One row of the side-by-side view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// The line of the left copy shown on this row; None leaves a gap.
    pub left: Option<usize>,
    pub right: Option<usize>,
    /// The two sides differ here: a changed line, or one only one side has.
    pub differs: bool,
}

/// Lines `left` and `right` up, the way a line diff matches them, giving
/// up on a closer match at `by`. Every line of each side appears exactly
/// once, in order.
pub fn align<'a>(
    left: &[&'a str],
    right: &[&'a str],
    words: &mut Words<'a>,
    by: Instant,
) -> Vec<Row> {
    let ops = capture_diff_slices_deadline(Algorithm::Myers, left, right, Some(by));
    let mut rows = Vec::with_capacity(left.len().max(right.len()));
    for op in ops {
        let (tag, old, new) = op.as_tag_tuple();
        match tag {
            DiffTag::Equal => rows.extend(old.zip(new).map(|(l, r)| Row {
                left: Some(l),
                right: Some(r),
                differs: false,
            })),
            DiffTag::Delete => rows.extend(old.map(|l| Row {
                left: Some(l),
                right: None,
                differs: true,
            })),
            DiffTag::Insert => rows.extend(new.map(|r| Row {
                left: None,
                right: Some(r),
                differs: true,
            })),
            // Changed lines face each other, and those that are like none
            // of the other side do as they come.
            DiffTag::Replace => {
                let both = pairs(&left[old.clone()], &right[new.clone()], words, by);
                let (mut l, mut r) = (old.start, new.start);
                let mut facing = |old: Range<usize>, new: Range<usize>| {
                    rows.extend((0..old.len().max(new.len())).map(|k| {
                        let l = (k < old.len()).then(|| old.start + k);
                        let r = (k < new.len()).then(|| new.start + k);
                        // A match that was given up on leaves some that don't.
                        let differs = l.map(|l| left[l]) != r.map(|r| right[r]);
                        Row {
                            left: l,
                            right: r,
                            differs,
                        }
                    }));
                };
                for (i, j) in both {
                    let (i, j) = (old.start + i, new.start + j);
                    // Those that are like none of the other side: the longer
                    // side runs on against gaps.
                    facing(l..i, r..j);
                    facing(i..i + 1, j..j + 1);
                    (l, r) = (i + 1, j + 1);
                }
                facing(l..old.end, r..new.end);
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn align(left: &[&str], right: &[&str]) -> Vec<Row> {
        within(left, right, Duration::from_secs(2))
    }

    fn within(left: &[&str], right: &[&str], budget: Duration) -> Vec<Row> {
        super::align(left, right, &mut Words::default(), Instant::now() + budget)
    }

    fn row(left: Option<usize>, right: Option<usize>, differs: bool) -> Row {
        Row {
            left,
            right,
            differs,
        }
    }

    #[test]
    fn changed_lines_face_each_other_and_added_ones_face_a_gap() {
        let here = ["fn main() {", "    old();", "}", "// end"];
        let there = [
            "fn main() {",
            "    new();",
            "}",
            "fn extra() {}",
            "// end",
            "// more",
        ];
        assert_eq!(
            align(&here, &there),
            vec![
                row(Some(0), Some(0), false),
                row(Some(1), Some(1), true),
                row(Some(2), Some(2), false),
                row(None, Some(3), true),
                row(Some(3), Some(4), false),
                row(None, Some(5), true),
            ]
        );
    }

    /// One line on top would else have each of the others face a stranger.
    #[test]
    fn a_changed_line_faces_the_one_it_is_most_like() {
        let here = ["let beds = 4;", "let rows = 12;", "let path = 0.5;"];
        let there = [
            "// All in metres.",
            "let beds = 5;",
            "let rows = 14;",
            "let path = 0.6;",
        ];
        assert_eq!(
            align(&here, &there),
            vec![
                row(None, Some(0), true),
                row(Some(0), Some(1), true),
                row(Some(1), Some(2), true),
                row(Some(2), Some(3), true),
            ]
        );
    }

    #[test]
    fn empty_copies_give_no_rows_and_one_empty_side_gives_gaps() {
        assert!(align(&[], &[]).is_empty());
        assert_eq!(align(&["a"], &[]), vec![row(Some(0), None, true)]);
    }

    /// Nothing says of a line that is the same that it changed, however soon
    /// the search for a match ends.
    #[test]
    fn lines_that_face_each_other_and_are_the_same_never_differ() {
        let here: Vec<String> = (0..3_000).map(|i| format!("{}", i * 7 % 10)).collect();
        let there: Vec<String> = (0..3_000).map(|i| format!("{}", i * 3 % 10)).collect();
        let here: Vec<&str> = here.iter().map(String::as_str).collect();
        let there: Vec<&str> = there.iter().map(String::as_str).collect();
        for r in within(&here, &there, Duration::ZERO) {
            let same = r
                .left
                .zip(r.right)
                .is_some_and(|(l, r)| here[l] == there[r]);
            assert_eq!(r.differs, !same, "{r:?}");
        }
    }

    #[test]
    fn a_large_file_that_changed_everywhere_still_lines_up_every_line_in_time() {
        let here: Vec<String> = (0..20_000)
            .map(|i| format!("line {}", i * 7 % 1000))
            .collect();
        let there: Vec<String> = (0..20_000)
            .map(|i| format!("line {}", i * 13 % 997))
            .collect();
        let here: Vec<&str> = here.iter().map(String::as_str).collect();
        let there: Vec<&str> = there.iter().map(String::as_str).collect();
        let rows = within(&here, &there, Duration::from_millis(300));
        let left: Vec<usize> = rows.iter().filter_map(|r| r.left).collect();
        let right: Vec<usize> = rows.iter().filter_map(|r| r.right).collect();
        assert_eq!(left, (0..20_000).collect::<Vec<_>>());
        assert_eq!(right, (0..20_000).collect::<Vec<_>>());
    }
}
