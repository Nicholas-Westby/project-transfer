use super::super::{kind, samples};
use super::*;
use image::{ImageFormat, Rgba, RgbaImage};

/// Nothing in it repeats, so no PNG of it is small.
fn noise(wide: u32, high: u32, a: u8) -> Picture {
    let mut n = 7_u32;
    let image = RgbaImage::from_fn(wide, high, |_, _| {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let [_, r, g, b] = n.to_le_bytes();
        Rgba([r, g, b, a])
    });
    Picture::read(&samples::stored(&image, ImageFormat::Png)).unwrap()
}

#[test]
fn a_picture_that_fits_arrives_as_it_is() {
    for a in [255, 128] {
        let picture = noise(60, 40, a);
        let sent = png_within(&picture, 1 << 20).unwrap();
        let read = Picture::read(&sent).unwrap();
        assert_eq!(read.kind, kind::PNG);
        assert_eq!(read.see_through, a < 255);
        assert_eq!(read.pixels, picture.pixels);
    }
}

#[test]
fn one_that_does_not_is_made_smaller_until_it_does() {
    let picture = noise(600, 300, 255);
    let sent = png_within(&picture, 50_000).unwrap();
    assert!(
        sent.len() <= 50_000 && sent.len() > 20_000,
        "{}",
        sent.len()
    );
    let [wide, high] = Picture::read(&sent).unwrap().sides();
    assert!(
        wide < 600 && wide.abs_diff(2 * high) <= 2,
        "{wide} × {high}"
    );
    let long = noise(1_600, 20, 255);
    let sent = Picture::read(&png_within(&long, 1 << 20).unwrap()).unwrap();
    assert_eq!(sent.sides(), [LONGEST, 16]);
    assert_eq!(png_within(&picture, 10), None, "no picture is so small");
}
