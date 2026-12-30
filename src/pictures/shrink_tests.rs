use super::*;

fn grey(size: [usize; 2], pixels: &[u8]) -> ColorImage {
    ColorImage::new(
        size,
        pixels.iter().map(|l| Color32::from_gray(*l)).collect(),
    )
}

fn values(image: &ColorImage) -> Vec<u8> {
    image.pixels().iter().map(|p| p.r()).collect()
}

#[test]
fn a_smaller_copy_is_the_average_of_what_it_stands_for() {
    let from = grey([4, 2], &[0, 100, 50, 50, 200, 100, 50, 250]);
    let half = smaller(&from, [2, 1]);
    assert_eq!(half.resolution(), [2, 1]);
    assert_eq!(values(&half), [100, 100]);
}

/// Three pixels into two: the one in the middle goes half to each.
#[test]
fn a_pixel_between_two_goes_to_both() {
    let from = grey([3, 1], &[0, 120, 240]);
    assert_eq!(values(&smaller(&from, [2, 1])), [40, 200]);
    let from = grey([1, 3], &[0, 120, 240]);
    assert_eq!(values(&smaller(&from, [1, 2])), [40, 200]);
}

/// However odd the sizes are, a plain picture stays plain to its edges.
#[test]
fn an_even_picture_stays_even() {
    for from in [[7, 5], [100, 3], [31, 64], [1, 9]] {
        let plain = ColorImage::filled(from, Color32::from_rgb(10, 200, 77));
        for to in [[1, 1], [3, 2], [6, 5], [30, 9]] {
            let small = smaller(&plain, to);
            let size = [to[0].min(from[0]), to[1].min(from[1])];
            assert_eq!(small.resolution(), size, "{from:?} to {to:?}");
            let same = small.pixels().iter().all(|p| *p == plain.pixels()[0]);
            assert!(same, "{from:?} to {to:?}: {:?}", small.pixels());
        }
    }
}

#[test]
fn what_is_see_through_stays_so_and_does_not_darken_its_edge() {
    let red = Color32::from_rgb(255, 0, 0);
    let from = ColorImage::new([2, 1], vec![red, Color32::TRANSPARENT]);
    let one = smaller(&from, [1, 1]).pixels()[0];
    assert_eq!(one.to_array(), [128, 0, 0, 128]);
}

#[test]
fn a_picture_fits_with_its_proportions() {
    assert_eq!(within([800, 600], 4096), [800, 600]);
    assert_eq!(within([8000, 6000], 4000), [4000, 3000]);
    assert_eq!(within([10_000, 1], 100), [100, 1]);
    assert_eq!(within([3, 9_000], 90), [1, 90]);
}

#[test]
fn a_long_picture_keeps_more_of_its_length_than_a_square_one() {
    let fitted = |size| super::fitted(size, 8_192, 4_096 * 4_096);
    assert_eq!(fitted([4_096, 4_096]), [4_096, 4_096]);
    assert_eq!(fitted([5_000, 5_000]), [4_096, 4_096]);
    assert_eq!(fitted([1_200, 8_000]), [1_200, 8_000]);
    // The screenshot of a page.
    assert_eq!(fitted([1_200, 9_000]), [1_092, 8_192]);
    // That of a phone's camera, and one wide in both limits.
    assert_eq!(fitted([8_160, 6_120]), [4_729, 3_547]);
    assert_eq!(fitted([20_000, 10_000]), [5_792, 2_896]);
    assert_eq!(fitted([65_535, 1]), [8_192, 1]);
    for size in [fitted([7_071, 7_071]), fitted([30_001, 1_666])] {
        assert!(size[0] * size[1] <= 4_096 * 4_096, "{size:?}");
    }
}

/// Each row is asked for once and in order, so that a file's pixels can be
/// gone through as they are.
#[test]
fn the_rows_are_read_once_in_order() {
    let mut asked = Vec::new();
    let small = shrunk([2, 5], [1, 2], |y, row| {
        asked.push(y);
        row.fill(Color32::WHITE);
    });
    assert_eq!(asked, [0, 1, 2, 3, 4]);
    assert_eq!(small.pixels(), [Color32::WHITE; 2]);
}
