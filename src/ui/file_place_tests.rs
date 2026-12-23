use super::*;

/// Copies scrolled down by `rows` rows that were last taken to `to`.
fn at(rows: f32, to: Option<usize>) -> Place {
    Place {
        offset: vec2(0.0, rows * ROW),
        to,
    }
}

const VIEW: f32 = 20.0 * ROW;

#[test]
fn a_person_is_at_the_first_difference_that_shows() {
    let runs = [5..6, 12..14, 100..160, 300..301];
    let is = |rows: f32| at(rows, None).at(&runs, VIEW);
    assert_eq!(is(0.0), Some(0));
    assert_eq!(is(5.4), Some(0), "more than half of its line");
    assert_eq!(is(5.6), Some(1));
    assert_eq!(is(13.6), None);
    assert_eq!(is(80.4), None);
    assert_eq!(is(80.6), Some(2));
    // One longer than what shows, seen from its middle.
    assert_eq!(is(130.0), Some(2));
    assert_eq!(at(0.0, None).at(&[], VIEW), None);
}

#[test]
fn the_difference_gone_to_counts_while_it_shows() {
    let runs = [5..6, 12..14, 100..160];
    assert_eq!(at(0.0, Some(1)).at(&runs, VIEW), Some(1));
    assert_eq!(at(5.6, Some(0)).at(&runs, VIEW), Some(1), "out of sight");
    // Of a file that was read again and has fewer of them.
    assert_eq!(at(0.0, Some(7)).at(&runs, VIEW), Some(0));
}

#[test]
fn the_next_and_the_one_before_are_beside_where_a_person_is() {
    let runs = [5..6, 12..14, 100..160];
    let beside = |rows: f32, to| at(rows, to).beside(&runs, VIEW);
    assert_eq!(beside(0.0, Some(0)), [None, Some(1)]);
    assert_eq!(beside(0.0, Some(1)), [Some(0), Some(2)]);
    assert_eq!(beside(98.0, Some(2)), [Some(1), None]);
    // Between two that don't show, and past the last.
    assert_eq!(beside(50.0, Some(0)), [Some(1), Some(2)]);
    assert_eq!(beside(200.0, None), [Some(2), None]);
    assert_eq!(at(0.0, None).beside(&[], VIEW), [None, None]);
}
