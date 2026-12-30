use super::*;

/// The places of a picture `size` large in which every pixel in `blocks`
/// differs wholly.
fn places(size: [usize; 2], blocks: &[Place]) -> Vec<Place> {
    let mut squares = Squares::new(size);
    for b in blocks {
        for y in b.min[1]..b.max[1] {
            for x in b.min[0]..b.max[0] {
                squares.mark(x, y, 1.0);
            }
        }
    }
    squares.places(Fit::Same)
}

fn at(x: usize, y: usize, wide: usize, high: usize) -> Place {
    Place {
        min: [x, y],
        max: [x + wide, y + high],
    }
}

#[test]
fn a_place_is_as_large_as_what_differs() {
    let one = at(300, 40, 90, 12);
    assert_eq!(places([640, 480], &[one]), [one]);
    assert_eq!(places([640, 480], &[]), []);
    // A single pixel, in a picture as small as an icon.
    assert_eq!(places([16, 16], &[at(15, 15, 1, 1)]), [at(15, 15, 1, 1)]);
}

#[test]
fn what_is_close_together_is_one_place_and_the_rest_from_the_top_down() {
    let word = [
        at(100, 200, 10, 10),
        at(114, 200, 10, 10),
        at(127, 203, 9, 9),
    ];
    let (above, beside) = (at(400, 10, 5, 5), at(500, 200, 5, 5));
    let all = [&word[..], &[beside, above]].concat();
    let found = places([640, 480], &all);
    assert_eq!(found, [above, at(100, 200, 36, 12), beside]);
}

/// Something that grows on the way may reach a place it passed before.
#[test]
fn places_that_touch_once_joined_are_one() {
    let ring = [
        at(0, 0, 200, 8),
        at(0, 0, 8, 200),
        at(192, 0, 8, 200),
        at(0, 192, 200, 8),
        at(90, 90, 20, 20),
    ];
    assert_eq!(places([640, 480], &ring), [at(0, 0, 200, 200)]);
}

#[test]
fn there_are_never_more_than_a_handful() {
    let spots = (0..40).flat_map(|y| (0..40).map(move |x| at(x * 100, y * 100, 3, 3)));
    let found = places([4_000, 4_000], &spots.collect::<Vec<_>>());
    assert!((1..=MOST).contains(&found.len()), "{found:?}");
    let row: Vec<_> = (0..12).map(|i| at(i * 50 + i * i, 5, 2, 2)).collect();
    let found = places([1_000, 100], &row);
    assert!((2..=MOST).contains(&found.len()), "{found:?}");
    assert_eq!((found[0].min, found[0].max[1]), ([0, 5], 7));
}

/// As a JPEG saved again has round its lines, however many.
#[test]
fn faint_pixels_are_no_place_until_a_square_is_full_of_them() {
    // The last square of a row, half of which is cut off.
    let faint = |much, each: usize, fit| {
        let mut squares = Squares::new([100, 100]);
        for i in (0..32).step_by(each) {
            squares.mark(96 + i % 4, 40 + i / 4, much);
        }
        squares.places(fit).len()
    };
    assert_eq!(faint(0.3, 8, Fit::Same), 0);
    assert_eq!(faint(0.4, 8, Fit::Same), 1);
    assert_eq!(faint(0.15, 1, Fit::Same), 1);
    assert_eq!(faint(0.05, 1, Fit::Same), 0);
    // Where one was made smaller, twice as much has to.
    assert_eq!(faint(0.4, 8, Fit::Scaled), 0);
    assert_eq!(faint(0.8, 8, Fit::Scaled), 1);
    assert_eq!(faint(0.15, 1, Fit::Scaled), 0);
}
