use super::*;

fn light(c: Color32) -> f32 {
    0.299 * f32::from(c.r()) + 0.587 * f32::from(c.g()) + 0.114 * f32::from(c.b())
}

/// So that it reads without telling the colours apart.
#[test]
fn a_stronger_difference_is_lighter_and_all_stand_out() {
    let steps: Vec<f32> = (0..=20).map(|i| light(color(i as f32 / 20.0))).collect();
    assert!(steps.is_sorted_by(|a, b| a < b), "{steps:?}");
    assert!(steps[0] > dimmed(Color32::WHITE), "{steps:?}");
    let [r, g, b, _] = color(0.0).to_array();
    assert!(r.abs_diff(g) > 100 && b.abs_diff(g) > 50, "it has a hue");
}

/// Drawn a tenth as large, a line one pixel wide would be gone.
#[test]
fn a_thin_line_shows_in_every_copy() {
    let ground = ColorImage::filled([1_000, 600], Color32::WHITE);
    let mut heat = Heat::new([1_000, 600]);
    for y in 0..600 {
        heat.mark(500, y, 1.0);
    }
    let all = heat.over(&ground, &ground);
    for wide in [1_000.0, 500.0, 250.0, 10.0] {
        let copy = all.for_side(wide, 4_096);
        let (x, y) = (copy.width() / 2, copy.height() / 2);
        assert_eq!(copy[(x, y)], color(1.0), "{wide}");
        assert_eq!(copy[(x + 1, y)], Color32::from_gray(99), "{wide}");
    }
}

#[test]
fn a_huge_picture_has_one_that_is_no_larger_than_it_needs() {
    let sizes = |size| Heat::new(size).size();
    // A dense screen, and a long page.
    assert_eq!(sizes([3_840, 2_160]), [3_840, 2_160]);
    assert_eq!(sizes([1_093, 8_192]), [1_093, 8_192]);
    assert_eq!(sizes([4_096, 4_096]), [2_048, 2_048]);
    let ground = ColorImage::filled([400, 31], Color32::BLACK);
    let mut heat = Heat::of([400, 31], 2);
    heat.mark(399, 30, 0.0);
    let all = heat.over(&ground, &ground);
    assert_eq!(all.largest().resolution(), [200, 16]);
    assert_eq!(all.largest()[(0, 0)], Color32::from_gray(18));
    assert!(all.largest()[(199, 15)].r() > 100);
}

/// Where only the second of the two is, that one shows.
#[test]
fn what_one_picture_lacks_is_the_other() {
    let dark = ColorImage::filled([4, 4], Color32::BLACK);
    let long = ColorImage::filled([4, 8], Color32::WHITE);
    let all = Heat::new([4, 8]).over(&dark, &long);
    let grey = |x, y| all.largest()[(x, y)].r();
    assert_eq!((grey(0, 0), grey(0, 7)), (18, 99));
}
