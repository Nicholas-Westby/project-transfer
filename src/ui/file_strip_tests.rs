use super::super::file_place::showing;
use super::*;

/// A row on which the copy on the left has something, or the one on the
/// right does.
fn row(left: Option<usize>, right: Option<usize>, differs: bool) -> Piece {
    Piece {
        pair: left.or(right).unwrap_or_default(),
        at: [0..1, 0..1],
        has: [left.is_some(), right.is_some()],
        differs,
        fold: None,
    }
}

/// The runs of `rows` that differ.
fn runs(rows: &[Piece]) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    for i in (0..rows.len()).filter(|&i| rows[i].differs) {
        match runs.last_mut() {
            Some(last) if last.end == i => last.end = i + 1,
            _ => runs.push(only(i)),
        }
    }
    runs
}

/// The run that is row `n` alone.
fn only(n: usize) -> Range<usize> {
    n..n + 1
}

/// `total` rows of which those `changed` differ in both copies.
fn rows(total: usize, changed: &[Range<usize>]) -> Vec<Piece> {
    let differs = |n: usize| changed.iter().any(|r| r.contains(&n));
    (0..total)
        .map(|n| row(Some(n), Some(n), differs(n)))
        .collect()
}

fn marks_of(rows: &[Piece], tall: f32) -> Vec<Mark> {
    marks(rows, &runs(rows), tall)
}

#[test]
fn a_mark_is_where_its_difference_is_in_the_file() {
    let all = marks_of(&rows(400, &[100..120, only(300)]), 400.0);
    let at: Vec<Rangef> = all.iter().map(|m| m.at).collect();
    assert_eq!(at, [Rangef::new(100.0, 120.0), Rangef::new(300.0, 304.0)]);
}

#[test]
fn one_line_of_a_huge_file_has_a_mark_that_can_be_seen_also_at_its_ends() {
    for line in [0, 50_000, 99_999] {
        let all = marks_of(&rows(100_000, &[only(line)]), 300.0);
        let [mark] = &all[..] else {
            panic!("{line}: {} marks", all.len())
        };
        assert_eq!(mark.at.span(), LEAST, "{line}");
        assert!(mark.at.min >= 0.0 && mark.at.max <= 300.0, "{line}");
    }
}

#[test]
fn differences_too_close_to_tell_apart_share_a_mark() {
    let close = rows(3_000, &[only(10), only(20), only(30), only(2_000)]);
    let all = marks_of(&close, 300.0);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].at, Rangef::new(1.0, 7.0));
    // Far enough apart, each has its own.
    let far = rows(300, &[only(10), only(20), only(30)]);
    assert_eq!(marks_of(&far, 300.0).len(), 3);
}

/// Or many of them would be one long bar, which says nothing of where.
#[test]
fn differences_a_few_lines_apart_keep_a_gap_between_their_marks() {
    let every: Vec<Range<usize>> = (7..1_420).step_by(14).map(only).collect();
    for tall in [300.0, 400.0, 700.0] {
        let all = marks_of(&rows(1_500, &every), tall);
        assert_eq!(all.len(), 101, "{tall}");
        for pair in all.windows(2) {
            let gap = pair[1].at.min - pair[0].at.max;
            assert!(gap >= 1.49 && pair[0].at.span() >= 1.0, "{tall}: {pair:?}");
        }
    }
    // Also after one that is longer than its line.
    let beside = marks_of(&rows(400, &[100..120, 121..140]), 400.0);
    assert_eq!(beside[0].at, Rangef::new(100.0, 119.5));
    assert_eq!(beside[1].at, Rangef::new(121.0, 140.0));
}

#[test]
fn a_mark_says_which_copy_has_the_lines() {
    let one_side = [
        row(Some(0), Some(0), false),
        row(Some(1), None, true),
        row(Some(2), Some(1), false),
        row(None, Some(2), true),
        row(Some(3), Some(3), false),
        row(Some(4), Some(4), true),
    ];
    let has: Vec<[bool; 2]> = marks_of(&one_side, 600.0).iter().map(|m| m.has).collect();
    assert_eq!(has, [[true, false], [false, true], [true, true]]);
    // One mark for two that are close says what either has.
    let mut many = vec![row(Some(0), Some(0), false); 3_000];
    many[10] = row(Some(1), None, true);
    many[14] = row(None, Some(1), true);
    assert_eq!(marks_of(&many, 300.0)[0].has, [true, true]);
}

/// Where a press at `y` on a strip as tall as 20 lines goes, in rows.
fn goes(rows: &[Piece], y: f32, dragged: bool) -> f32 {
    let (view, runs) = (20.0 * ROW, runs(rows));
    match to(&runs, rows.len(), view, view, y, dragged) {
        To::Difference(n) => showing(runs[n].start, view) / ROW,
        To::Down(y) => y / ROW,
    }
}

#[test]
fn a_press_on_a_mark_shows_its_difference_exactly_however_long_the_file() {
    // A point of the strip stands for 278 lines, 20 of which show.
    let huge = rows(100_000, &[only(33_333), 66_000..66_050]);
    for y in [116.0, 120.0, 123.0] {
        assert_eq!(goes(&huge, y, false), 33_331.0, "{y}");
    }
    assert_eq!(goes(&huge, 239.0, false), 65_998.0);
    // The nearest of two.
    let two = rows(100_000, &[only(33_333), only(34_333)]);
    assert_eq!(goes(&two, 120.0, false), 33_331.0);
    assert_eq!(goes(&two, 123.0, false), 34_331.0);
}

#[test]
fn a_press_beside_the_marks_and_a_drag_go_where_the_pointer_is() {
    let huge = rows(100_000, &[only(33_333)]);
    // That place in the middle of what shows, ten lines above it.
    assert_eq!(goes(&huge, 180.0, false).round(), 49_990.0);
    assert_eq!(goes(&huge, 120.0, true).round(), 33_323.0);
    // No further than the file goes.
    assert_eq!(goes(&huge, -20.0, true), 0.0);
    assert_eq!(goes(&huge, 400.0, true), 99_980.0);
}

/// Also where a point of the strip stands for more lines than show, and at
/// both ends of the file.
#[test]
fn the_frame_is_round_a_difference_in_view() {
    let view = 20.0 * ROW;
    for total in [300, 5_000, 100_000] {
        for n in [0, total / 3, total * 3 / 4, total - 30, total - 1] {
            let rows = rows(total, &[only(n)]);
            let mark = marks_of(&rows, 300.0)[0].at;
            let offset = showing(n, view).min(total as f32 * ROW - view);
            let frame = frame(total, view, 300.0, offset);
            let inside = frame.min <= mark.min + 0.01 && mark.max <= frame.max + 0.01;
            assert!(inside, "{n} of {total}: {frame:?} {mark:?}");
        }
    }
}

#[test]
fn the_frame_is_as_long_as_its_part_of_the_file_and_never_a_hair() {
    let view = 20.0 * ROW;
    // A tenth of the file shows, from its middle on.
    let tenth = frame(200, view, 300.0, 100.0 * ROW);
    assert!((tenth.min - 150.0).abs() < 0.01 && (tenth.max - 180.0).abs() < 0.01);
    assert_eq!(
        frame(100_000, view, 300.0, 0.0),
        Rangef::new(0.0, LEAST_FRAME)
    );
}
