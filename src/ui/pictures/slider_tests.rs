use super::*;

const SIGHT: Rect = Rect::from_min_max(pos2(100.0, 50.0), pos2(500.0, 350.0));

/// How far the marks are from the line at `x`, or from the edge it is past.
fn away(sight: Rect, x: f32) -> [Option<f32>; 2] {
    let [here, there] = marks(sight, x);
    let x = x.clamp(sight.left(), sight.right());
    for mark in [here, there].into_iter().flatten() {
        assert!(sight.x_range().contains(mark.left()), "{mark:?}");
        assert!(sight.x_range().contains(mark.right()), "{mark:?}");
    }
    [here.map(|m| x - m.right()), there.map(|m| m.left() - x)]
}

/// Wherever the line is, whatever shows says whose it is.
#[test]
fn each_copy_in_sight_has_the_mark_of_its_computer() {
    assert_eq!(away(SIGHT, 300.0), [Some(AWAY), Some(AWAY)]);
    // Where there is no more than a strip of one, the other has its mark.
    assert_eq!(away(SIGHT, 110.0), [None, Some(AWAY)]);
    assert_eq!(away(SIGHT, 490.0), [Some(AWAY), None]);
    // The window over the two was moved away from the line.
    assert_eq!(away(SIGHT, -900.0), [None, Some(AWAY)]);
    assert_eq!(away(SIGHT, 4_000.0), [Some(AWAY), None]);
}

#[test]
fn in_a_low_picture_they_are_beside_what_takes_hold_of_the_line() {
    let handle = |sight: Rect| Rect::from_center_size(pos2(300.0, sight.center().y), HANDLE);
    for tall in [300.0, 104.0, 103.0, 40.0, 4.0] {
        let sight = SIGHT.with_max_y(50.0 + tall);
        for mark in marks(sight, 300.0) {
            let mark = mark.expect("there is room beside the line");
            assert!(!mark.intersects(handle(sight)), "{tall}: {mark:?}");
        }
    }
}
