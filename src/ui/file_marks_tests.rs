use super::*;
use crate::viewer::within::{Words, stretches};
use std::time::{Duration, Instant};

const NONE: Vec<Range<usize>> = Vec::new();

/// What is marked in each of two lines that show whole.
fn both(a: &str, b: &str) -> [Vec<Range<usize>>; 2] {
    rows(a, b, [0..a.len(), 0..b.len()])
}

/// What is marked on the row that has `at` of the two.
fn rows(a: &str, b: &str, at: [Range<usize>; 2]) -> [Vec<Range<usize>>; 2] {
    let by = Instant::now() + Duration::from_secs(5);
    let all = stretches(a, b, &mut Words::default(), by);
    [marks(a, 0, &at, &all), marks(b, 1, &at, &all)]
}

fn some<const N: usize>(all: [(usize, usize); N]) -> Vec<Range<usize>> {
    all.map(|(from, to)| from..to).into()
}

#[test]
fn a_very_long_line_is_cut_where_it_is_drawn() {
    let long = "x".repeat(LONGEST + 50);
    let shown = cut(Cow::Borrowed(&long));
    assert_eq!(shown.chars().count(), LONGEST + 1);
    assert!(shown.ends_with('…'));
    assert!(matches!(cut(Cow::Borrowed("short")), Cow::Borrowed(_)));
}

#[test]
fn a_long_line_with_tabs_is_cut_the_same_way() {
    let tabs = "\t".repeat(3_000);
    let shown = shown_line(&tabs);
    assert_eq!(shown.chars().count(), LONGEST + 1);
    assert!(shown.ends_with('…'));
    assert_eq!(shown_line("a\tb"), "a   b");
}

#[test]
fn each_change_of_a_line_is_marked_in_characters_as_they_are_drawn() {
    assert_eq!(both("ab c", "ab d"), [some([(3, 4)]), some([(3, 4)])]);
    assert_eq!(
        both("one two three four", "1 two 3 four"),
        [some([(0, 3), (8, 13)]), some([(0, 1), (6, 7)])]
    );
    // A tab is as wide as the blanks it is drawn as.
    assert_eq!(both("a\tb", "a\tc"), [some([(4, 5)]), some([(4, 5)])]);
    assert_eq!(both("old", "new"), [NONE; 2]);
}

#[test]
fn a_line_that_lacks_words_has_a_mark_where_they_would_be() {
    assert_eq!(
        both("seeds and twine", "seeds twine"),
        [some([(6, 9)]), some([(6, 6)])]
    );
    // Blanks alone are all there is to mark.
    assert_eq!(both("a  b", "a b"), [some([(2, 3)]), some([(2, 2)])]);
}

#[test]
fn a_row_has_the_marks_of_what_it_shows() {
    let (a, b) = ("water the red bed", "water the tall green bed");
    // "water the " and the rest, as they stand in rows.
    let first = [0..10, 0..10];
    assert_eq!(rows(a, b, first), [NONE; 2]);
    let second = [10..17, 10..24];
    assert_eq!(rows(a, b, second), [some([(0, 3)]), some([(0, 10)])]);
    // One that goes on in the next row is marked in both.
    let (upper, lower) = ([10..13, 10..15], [13..17, 15..24]);
    assert_eq!(rows(a, b, upper), [some([(0, 3)]), some([(0, 4)])]);
    assert_eq!(rows(a, b, lower)[1], some([(0, 5)]));
}

/// Where the row the words start on has nothing of the line that lacks
/// them, that is a gap, and no other row has a mark for it.
#[test]
fn what_a_line_lacks_is_marked_once() {
    let (a, b) = ("seeds twine", "seeds and more twine");
    let whole = [0..11, 0..20];
    assert_eq!(rows(a, b, whole)[0], some([(6, 6)]));
    let before = [0..6, 0..6];
    assert_eq!(rows(a, b, before)[0], NONE);
    let after = [6..11, 15..20];
    assert_eq!(rows(a, b, after)[0], NONE);
}

#[test]
fn what_differs_past_where_a_long_line_is_cut_is_the_sign_that_it_goes_on() {
    let long = "x ".repeat(LONGEST / 2);
    let sign = some([(LONGEST, LONGEST + 1)]);
    let all = [format!("{long}one"), format!("{long}other")];
    assert_eq!(both(&all[0], &all[1]), [sign.clone(), sign.clone()]);
    // From within what is drawn to past it.
    let from = [
        format!("a {long}"),
        format!("a {}y z", "y ".repeat(LONGEST)),
    ];
    let [_, far] = both(&from[0], &from[1]);
    assert_eq!(far, NONE, "they share next to nothing");
    // A line that is just as long as is drawn has no such sign.
    let whole = [long.clone(), long[2..].to_string()];
    let [left, right] = both(&whole[0], &whole[1]);
    assert_eq!(left, some([(LONGEST - 2, LONGEST - 1)]));
    assert_eq!(right, some([(LONGEST - 2, LONGEST - 2)]));
}
