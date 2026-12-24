use super::*;

/// What a key does with the keyboard on the stop `here` of those at `tops`,
/// in content from 0 to 1000 of which 100 points show from `from` on: how
/// far down it scrolls, or nothing where the keyboard goes on.
fn reads_on(key: Key, tops: &[f32], here: usize, from: f32) -> Option<f32> {
    // As egui has them, with the content moved up.
    let tops: Vec<f32> = tops.iter().map(|t| t - from).collect();
    let (view, all) = (Rangef::new(0.0, 100.0), Rangef::new(-from, 1000.0 - from));
    reads(key, &tops, here, view, all).map(|by| -by)
}

#[test]
fn text_longer_than_a_page_scrolls_by_before_the_keyboard_goes_on() {
    let tops = [0.0, 500.0, 540.0];
    for from in [0.0, 80.0, 390.0] {
        assert_eq!(
            reads_on(Key::PageDown, &tops, 0, from),
            Some(80.0),
            "{from}"
        );
    }
    // The next stop shows, so it goes there.
    assert_eq!(reads_on(Key::PageDown, &tops, 0, 410.0), None);
    // Close by, there is nothing to miss on the way.
    assert_eq!(reads_on(Key::PageDown, &tops, 1, 450.0), None);
    for from in [500.0, 410.0, 10.0] {
        assert_eq!(reads_on(Key::PageUp, &tops, 1, from), Some(-80.0), "{from}");
    }
    assert_eq!(reads_on(Key::PageUp, &tops, 1, 0.0), None);
    assert_eq!(reads_on(Key::PageUp, &tops, 2, 520.0), None);
}

#[test]
fn what_is_under_the_last_stop_and_over_the_first_is_read_too() {
    let tops = [60.0, 930.0];
    // Less than a page of it is left.
    assert_eq!(reads_on(Key::PageDown, &tops, 1, 860.0), Some(80.0));
    assert_eq!(reads_on(Key::PageDown, &tops, 1, 900.0), None);
    assert_eq!(reads_on(Key::PageUp, &tops, 0, 40.0), Some(-80.0));
    assert_eq!(reads_on(Key::PageUp, &tops, 0, 0.0), None);
    assert_eq!(reads_on(Key::End, &tops, 1, 860.0), Some(ALL));
    assert_eq!(reads_on(Key::Home, &tops, 0, 40.0), Some(-ALL));
    // To the first and the last stop first.
    assert_eq!(reads_on(Key::End, &tops, 0, 0.0), None);
    assert_eq!(reads_on(Key::Home, &tops, 1, 900.0), None);
}

#[test]
fn a_stop_that_is_out_of_sight_comes_back_before_the_keyboard_leaves_it() {
    let tops = [300.0, 340.0];
    // Read on past it, and back over it.
    assert_eq!(reads_on(Key::PageUp, &tops, 0, 500.0), Some(-80.0));
    assert_eq!(reads_on(Key::PageDown, &tops, 0, 100.0), Some(80.0));
}
