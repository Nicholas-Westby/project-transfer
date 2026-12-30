use super::*;

#[test]
fn a_picture_fills_its_room_and_only_a_tiny_one_grows() {
    let room = vec2(600.0, 400.0);
    assert_eq!(fit(vec2(1_200.0, 400.0), room), vec2(600.0, 200.0));
    assert_eq!(fit(vec2(300.0, 1_600.0), room), vec2(75.0, 400.0));
    assert_eq!(fit(vec2(300.0, 200.0), room), vec2(300.0, 200.0));
    // An icon, each pixel of which is a square of whole points.
    assert_eq!(fit(vec2(16.0, 16.0), room), vec2(128.0, 128.0));
    assert_eq!(fit(vec2(48.0, 48.0), room), vec2(96.0, 96.0));
    assert_eq!(fit(vec2(16.0, 16.0), vec2(100.0, 60.0)), vec2(48.0, 48.0));
    // A line of pixels is a point thick, however long.
    assert_eq!(fit(vec2(6_000.0, 1.0), room), vec2(600.0, 1.0));
}

#[test]
fn what_it_stands_in_is_as_tall_as_it_needs() {
    let room = vec2(616.0, 500.0);
    assert_eq!(tall(vec2(1_200.0, 400.0), room), 216.0);
    assert_eq!(tall(vec2(100.0, 5_000.0), room), 500.0);
    assert_eq!(tall(vec2(300.0, 2.0), room), LEAST);
}
