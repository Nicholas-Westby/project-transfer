use super::super::{LONGEST, Picture, samples};
use super::*;
use image::{ImageFormat, Rgba, RgbaImage};

/// Six colours no two of which could be taken for one another, even where
/// a format keeps them only nearly.
const COLORS: [[u8; 4]; 6] = [
    [250, 10, 10, 255],
    [10, 250, 10, 255],
    [10, 10, 250, 255],
    [240, 240, 240, 255],
    [15, 15, 15, 255],
    [240, 240, 10, 255],
];

/// Three by two of them, each a block of `each` pixels either way.
fn blocks(each: u32) -> RgbaImage {
    RgbaImage::from_fn(3 * each, 2 * each, |x, y| {
        Rgba(COLORS[(y / each * 3 + x / each) as usize])
    })
}

fn near(a: Color32, b: [u8; 4]) -> bool {
    let off = |(a, b): (u8, u8)| a.abs_diff(b) < 30;
    a.to_array().into_iter().zip(b).all(off)
}

#[test]
fn every_format_reads_the_right_way_round() {
    for (format, name) in [
        (ImageFormat::Png, "PNG"),
        (ImageFormat::Jpeg, "JPEG"),
        (ImageFormat::Gif, "GIF"),
        (ImageFormat::WebP, "WebP"),
        (ImageFormat::Bmp, "BMP"),
        (ImageFormat::Ico, "icon"),
        (ImageFormat::Tiff, "TIFF"),
    ] {
        let read = Picture::read(&samples::stored(&blocks(16), format));
        let read = read.unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(read.facts(), format!("48 × 32 {name}"));
        let image = read.pixels.largest();
        assert_eq!(image.resolution(), [48, 32], "{name}");
        for (i, color) in COLORS.into_iter().enumerate() {
            let at = image[(i % 3 * 16 + 8, i / 3 * 16 + 8)];
            assert!(near(at, color), "{name}, block {i}: {at:?}");
        }
        assert!(!read.see_through, "{name}");
    }
}

/// As a camera held any of eight ways stores it.
#[test]
fn a_picture_stands_the_way_it_was_held() {
    for exif in 1..=8 {
        let turned = Orientation::from_exif(exif).unwrap();
        let mut want = DynamicImage::ImageRgba8(blocks(16));
        want.apply_orientation(turned);
        let want = want.into_rgba8();
        let read = Picture::read(&samples::held(&blocks(16), exif)).unwrap();
        assert_eq!(read.size, Some([want.width(), want.height()]), "{exif}");
        for y in (8..want.height()).step_by(16) {
            for x in (8..want.width()).step_by(16) {
                let at = read.pixels.largest()[(x as usize, y as usize)];
                let color = want.get_pixel(x, y).0;
                assert!(near(at, color), "{exif} at {x}, {y}: {at:?}");
            }
        }
    }
}

/// The size alone says so, before there is any memory for it.
#[test]
fn a_picture_with_too_many_pixels_is_not_begun() {
    let sizes = [[60_000, 60_000], [7_100, 7_100], [50_000_001, 1]];
    for [wide, high] in sizes {
        let png = samples::png_that_says(wide, high);
        assert_eq!(Picture::read(&png).unwrap_err(), Unread::TooLarge, "{wide}");
    }
    let mut gif = samples::stored(&blocks(1), ImageFormat::Gif);
    gif[6..10].fill(0xff);
    assert_eq!(Picture::read(&gif).unwrap_err(), Unread::TooLarge);
    let mut bmp = samples::stored(&blocks(1), ImageFormat::Bmp);
    bmp[18..22].copy_from_slice(&60_000_i32.to_le_bytes());
    bmp[22..26].copy_from_slice(&60_000_i32.to_le_bytes());
    assert_eq!(Picture::read(&bmp).unwrap_err(), Unread::TooLarge);
}

/// One with more than eight bits a colour is there twice for a moment: as
/// its file has it, and as it shows.
#[test]
fn a_picture_with_deeper_colours_may_have_fewer_pixels() {
    let read = |side, colors| Picture::read(&samples::png_with(side, side, colors));
    let (grey, all) = ([16, 0], [16, 6]);
    assert_eq!(read(7_000, grey).unwrap_err(), Unread::TooLarge);
    assert_eq!(read(4_800, all).unwrap_err(), Unread::TooLarge);
    // There is room for these, and nothing in them.
    for (side, colors) in [(7_000, [8, 0]), (6_000, grey), (4_600, all)] {
        assert_eq!(read(side, colors).unwrap_err(), Unread::Damaged, "{side}");
    }
}

#[test]
fn a_damaged_file_says_so_and_harms_nothing() {
    for format in [
        ImageFormat::Png,
        ImageFormat::Gif,
        ImageFormat::WebP,
        ImageFormat::Bmp,
        ImageFormat::Ico,
        ImageFormat::Tiff,
    ] {
        let whole = samples::stored(&blocks(16), format);
        let half = &whole[..whole.len() / 2];
        assert_eq!(Picture::read(half), Err(Unread::Damaged), "{format:?}");
    }
    assert_eq!(Picture::read(b"\x89PNG\r\n\x1a\n"), Err(Unread::Damaged));
    assert_eq!(Picture::read(b""), Err(Unread::NotOne));
    assert_eq!(Picture::read(b"Seeds\0"), Err(Unread::NotOne));
}

/// Whatever is made of a file, reading it ends and says something.
#[test]
fn a_file_with_any_byte_changed_is_read_or_refused() {
    for format in [
        ImageFormat::Png,
        ImageFormat::Jpeg,
        ImageFormat::Gif,
        ImageFormat::WebP,
        ImageFormat::Bmp,
        ImageFormat::Ico,
        ImageFormat::Tiff,
    ] {
        let whole = samples::stored(&blocks(2), format);
        for at in 0..whole.len().min(400) {
            for to in [0, 0x7f, 0xff] {
                let mut bytes = whole.clone();
                bytes[at] = to;
                let _ = Picture::read(&bytes);
            }
        }
    }
}

#[test]
fn a_large_picture_is_made_to_fit_and_says_how_large_it_is() {
    let wide = RgbaImage::from_fn(10_000, 40, |x, _| Rgba([(x / 40) as u8, 0, 0, 255]));
    let read = Picture::read(&samples::stored(&wide, ImageFormat::Png)).unwrap();
    assert_eq!(read.size, Some([10_000, 40]));
    assert_eq!(read.pixels.largest().resolution(), [LONGEST, 33]);
    let (first, last) = (
        read.pixels.largest()[(0, 0)],
        read.pixels.largest()[(LONGEST - 1, 32)],
    );
    assert_eq!((first.r(), last.r()), (0, 249));
}

#[test]
fn the_same_picture_is_the_same_however_it_is_stored() {
    let read = |image: &RgbaImage, format| Picture::read(&samples::stored(image, format)).unwrap();
    let png = read(&blocks(4), ImageFormat::Png);
    assert!(png.same_as(&read(&blocks(4), ImageFormat::Bmp)));
    assert!(png.same_as(&read(&blocks(4), ImageFormat::WebP)));
    let mut other = blocks(4);
    other.get_pixel_mut(5, 5).0[2] += 1;
    assert!(!png.same_as(&read(&other, ImageFormat::Png)));
    // As many pixels, in other rows.
    let long = RgbaImage::from_raw(24, 4, blocks(4).into_raw()).unwrap();
    assert!(!png.same_as(&read(&long, ImageFormat::Png)));
}

/// What nobody can see is no difference: a colour that is all see-through.
/// What a wider colour has that the screen doesn't show is one.
#[test]
fn only_what_a_picture_shows_makes_it_another() {
    let clear = |hidden: u8| {
        let image = RgbaImage::from_fn(4, 4, |x, _| match x {
            0 => Rgba([hidden, hidden, 0, 0]),
            _ => Rgba([1, 2, 3, 200]),
        });
        Picture::read(&samples::stored(&image, ImageFormat::Png)).unwrap()
    };
    assert!(clear(0).see_through);
    assert!(clear(0).same_as(&clear(99)));
    let deep = |low: u16| {
        let image = image::ImageBuffer::from_fn(4, 4, |_, _| image::Rgb([0x8000 + low, 0, 0]));
        let image = DynamicImage::ImageRgb16(image);
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, ImageFormat::Png).unwrap();
        Picture::read(&bytes.into_inner()).unwrap()
    };
    assert_eq!(deep(0).pixels.largest(), deep(1).pixels.largest());
    assert!(!deep(0).same_as(&deep(1)));
}
