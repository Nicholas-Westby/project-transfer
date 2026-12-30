use super::*;
use egui::Color32;

fn plain(size: [usize; 2]) -> Copies {
    Copies::of(ColorImage::filled(size, Color32::WHITE))
}

fn sizes(copies: &Copies) -> Vec<[usize; 2]> {
    copies.0.iter().map(|c| c.resolution()).collect()
}

#[test]
fn a_picture_keeps_smaller_copies_of_itself() {
    let large = plain([1_000, 333]);
    let want = [[1_000, 333], [500, 167], [250, 84], [125, 42]];
    assert_eq!(sizes(&large), want);
    assert_eq!(sizes(&plain([16, 16])), [[16, 16]]);
    assert_eq!(large.bytes(), (333_000 + 83_500 + 21_000 + 5_250) * 4);
    let drawn = Copies::drawn([1_000, 333], |size| ColorImage::filled(size, Color32::RED));
    assert_eq!(sizes(&drawn), want);
}

/// Never one that would be blown up, unless there is none larger, and never
/// one the graphics card doesn't take.
#[test]
fn what_draws_gets_the_copy_nearest_its_size() {
    let copies = plain([1_000, 333]);
    let wide = |wide, most| copies.for_side(wide, most).width();
    assert_eq!(wide(2_000.0, 4_096), 1_000);
    assert_eq!(wide(1_000.0, 4_096), 1_000);
    assert_eq!(wide(501.0, 4_096), 1_000);
    assert_eq!(wide(500.0, 4_096), 500);
    assert_eq!(wide(10.0, 4_096), 125);
    assert_eq!(wide(900.0, 512), 500);
    assert_eq!(wide(10.0, 512), 125);
    assert_eq!(wide(900.0, 8), 125);
}

/// Every copy of it is as wide as it shows.
#[test]
fn a_line_of_pixels_is_drawn_from_a_copy_as_long_as_it_shows() {
    let copies = plain([1, 700]);
    let high = |long| copies.for_side(long, 4_096).height();
    assert_eq!([700.0, 350.0, 351.0, 9.0].map(high), [700, 350, 700, 88]);
}

/// The state it is part of is written out where something goes wrong.
#[test]
fn copies_written_out_have_none_of_their_pixels() {
    assert_eq!(format!("{:?}", plain([4, 3])), "4 × 3 pixels");
}
