use super::super::{kind, samples};
use super::*;
use image::{ImageFormat, Rgb, RgbImage, RgbaImage};
use std::time::Duration;

fn soon() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

/// A pattern no part of which is like another, so that anything out of its
/// place differs.
fn garden(wide: u32, high: u32) -> RgbImage {
    RgbImage::from_fn(wide, high, |x, y| {
        Rgb([
            (x * 5 % 251) as u8,
            (y * 7 % 241) as u8,
            ((x + y) * 3 % 239) as u8,
        ])
    })
}

fn read(image: &RgbImage) -> Picture {
    Picture::read(&samples::png(image)).unwrap()
}

/// `image` with a block of it another colour.
fn with_block(image: &RgbImage, min: [u32; 2], max: [u32; 2], color: [u8; 3]) -> RgbImage {
    let mut image = image.clone();
    for y in min[1]..max[1] {
        for x in min[0]..max[0] {
            image.put_pixel(x, y, Rgb(color));
        }
    }
    image
}

#[test]
fn what_differs_is_counted_and_boxed() {
    let plain = RgbImage::from_pixel(200, 100, Rgb([30, 60, 90]));
    let other = with_block(&plain, [120, 40], [160, 60], [230, 220, 90]);
    let found = compare(&read(&plain), &read(&other), soon()).unwrap();
    assert_eq!((found.verdict, found.fit), (Verdict::Differ, Fit::Same));
    assert_eq!(found.share, 800.0 / 20_000.0);
    let place = Place {
        min: [120, 40],
        max: [160, 60],
    };
    assert_eq!(found.places, [place]);
    let heat = found.heat.largest();
    assert_eq!(heat.resolution(), [200, 100]);
    let grey = |c: Color32| c.r() == c.g() && c.g() == c.b();
    assert!(grey(heat[(10, 10)]) && grey(heat[(119, 50)]));
    assert!(!grey(heat[(120, 50)]) && !grey(heat[(159, 59)]));
}

#[test]
fn the_same_picture_in_another_file_has_no_differences() {
    let image = garden(90, 60);
    let bmp = samples::stored(
        &RgbaImage::from_fn(90, 60, |x, y| {
            let [r, g, b] = image.get_pixel(x, y).0;
            image::Rgba([r, g, b, 255])
        }),
        ImageFormat::Bmp,
    );
    let found = compare(&read(&image), &Picture::read(&bmp).unwrap(), soon()).unwrap();
    assert_eq!((found.verdict, found.share), (Verdict::Same, 0.0));
    assert!(found.places.is_empty());
}

#[test]
fn what_nobody_can_see_is_no_difference() {
    let plain = RgbImage::from_pixel(80, 80, Rgb([120, 120, 120]));
    let near = with_block(&plain, [0, 0], [80, 40], [122, 121, 123]);
    let found = compare(&read(&plain), &read(&near), soon()).unwrap();
    assert_eq!((found.verdict, found.share), (Verdict::Alike, 0.0));
    let seen = with_block(&plain, [0, 0], [80, 40], [130, 130, 130]);
    let found = compare(&read(&plain), &read(&seen), soon()).unwrap();
    assert_eq!((found.verdict, found.share), (Verdict::Differ, 0.5));
}

/// A single pixel as far off as can be is seen and boxed.
#[test]
fn one_pixel_is_found() {
    let plain = RgbImage::from_pixel(640, 480, Rgb([0, 0, 0]));
    let dot = with_block(&plain, [639, 479], [640, 480], [255, 255, 255]);
    let found = compare(&read(&plain), &read(&dot), soon()).unwrap();
    assert_eq!(found.places.len(), 1);
    assert_eq!(found.places[0].max, [640, 480]);
    assert!(found.share > 0.0 && found.share < 0.000_01);
}

/// The screenshot of a page: lines of strokes as thin as those of text, dark
/// on light, with edges in between as letters have.
fn page() -> RgbImage {
    let mut page = RgbImage::from_pixel(640, 480, Rgb([250, 250, 252]));
    for (n, (row, column)) in (0..24)
        .flat_map(|r| (0..60).map(move |c| (r, c)))
        .enumerate()
    {
        let shape = (n as u32).wrapping_mul(2_654_435_761) >> 24;
        // The ends of its words.
        if shape.is_multiple_of(7) {
            continue;
        }
        let (left, top) = (20 + column * 10, 16 + row * 19);
        for (x, y) in (0..11).flat_map(|y| (0..7).map(move |x| (x, y))) {
            let upright = [0, 3, 6].iter().position(|at| *at == x);
            let level = [0, 5, 10].iter().position(|at| *at == y);
            let inked = [upright.map(|i| i as u32), level.map(|i| i as u32 + 3)];
            let ink = match inked.into_iter().flatten().any(|bit| shape >> bit & 1 == 1) {
                true => 40,
                false if x % 3 == 1 && shape >> (x / 3) & 1 == 1 => 170,
                false => continue,
            };
            page.put_pixel(left + x, top + y, Rgb([ink, ink, ink + 8]));
        }
    }
    page
}

/// Its lines are a little off, and that is all.
#[test]
fn the_same_picture_at_half_its_size_differs_in_no_place() {
    use image::imageops::{FilterType, resize};
    let page = page();
    for filter in [
        FilterType::Triangle,
        FilterType::CatmullRom,
        FilterType::Lanczos3,
    ] {
        let half = resize(&page, 320, 240, filter);
        let found = compare(&read(&page), &read(&half), soon()).unwrap();
        assert_eq!((found.verdict, found.fit), (Verdict::Differ, Fit::Scaled));
        assert_eq!(found.places, [], "{filter:?}: {}", found.share);
    }
    // A word that isn't there is one all the same.
    let other = with_block(&page, [120, 205], [190, 218], [250, 250, 252]);
    let half = resize(&other, 320, 240, FilterType::Lanczos3);
    let found = compare(&read(&page), &read(&half), soon()).unwrap();
    assert_eq!(found.places.len(), 1);
}

#[test]
fn a_jpeg_saved_again_differs_in_no_place() {
    let page = page();
    let jpeg = |quality| {
        let mut bytes = Vec::new();
        let to = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality);
        page.write_with_encoder(to).unwrap();
        Picture::read(&bytes).unwrap()
    };
    for quality in [75, 85, 95] {
        let found = compare(&read(&page), &jpeg(quality), soon()).unwrap();
        assert_eq!(found.places, [], "{quality}: {}", found.share);
    }
}

/// It is only faint if it can't be seen well, not because it is small.
#[test]
fn one_pixel_that_can_be_seen_is_a_place() {
    let plain = RgbImage::from_pixel(640, 480, Rgb([100, 100, 100]));
    let places = |to: u8| {
        let dot = with_block(&plain, [300, 200], [301, 201], [to; 3]);
        let found = compare(&read(&plain), &read(&dot), soon()).unwrap();
        assert_eq!(found.verdict, Verdict::Differ, "{to}");
        found.places.len()
    };
    assert_eq!([places(230), places(170), places(120)], [1, 1, 0]);
}

#[test]
fn a_picture_made_larger_compares_at_the_size_of_the_other() {
    let small = garden(64, 48);
    let large = RgbImage::from_fn(192, 144, |x, y| *small.get_pixel(x / 3, y / 3));
    let found = compare(&read(&large), &read(&small), soon()).unwrap();
    assert_eq!((found.verdict, found.fit), (Verdict::Alike, Fit::Scaled));
    assert_eq!((found.size, found.covers), ([64, 48], [[64, 48]; 2]));
    let other = with_block(&large, [96, 72], [192, 144], [255, 0, 255]);
    let found = compare(&read(&small), &read(&other), soon()).unwrap();
    assert!((found.share - 0.25).abs() < 0.01, "{}", found.share);
    assert_eq!(found.places.len(), 1);
    assert_eq!(found.places[0].max, [64, 48]);
}

/// As when a page got longer: what is above still lines up.
#[test]
fn what_only_one_picture_covers_differs() {
    let long = garden(100, 90);
    let short = image::imageops::crop_imm(&long, 0, 0, 100, 80).to_image();
    for turned in [false, true] {
        let [a, b] = if turned {
            [&long, &short]
        } else {
            [&short, &long]
        };
        let found = compare(&read(a), &read(b), soon()).unwrap();
        assert_eq!((found.verdict, found.fit), (Verdict::Differ, Fit::Corner));
        assert_eq!(found.size, [100, 90]);
        assert_eq!(found.covers[usize::from(!turned)], [100, 90]);
        assert_eq!(found.share, 1_000.0 / 9_000.0);
        let below = Place {
            min: [0, 80],
            max: [100, 90],
        };
        assert_eq!(found.places, [below]);
    }
}

/// Neither covers what is right of the one and under the other.
#[test]
fn what_neither_picture_covers_is_not_counted() {
    let plain = |wide, high| read(&RgbImage::from_pixel(wide, high, Rgb([9, 9, 9])));
    let found = compare(&plain(100, 10), &plain(10, 100), soon()).unwrap();
    assert_eq!(found.size, [100, 100]);
    assert_eq!(found.share, 1_800.0 / 1_900.0);
}

/// Made smaller to show, both by as much, a line is at its place in both.
#[test]
fn pictures_too_large_to_show_are_compared_as_they_show() {
    let wide = |high| RgbImage::from_fn(10_000, high, |x, _| Rgb([(x / 50) as u8, 0, 0]));
    let found = compare(&read(&wide(40)), &read(&wide(60)), soon()).unwrap();
    assert_eq!(found.covers, [[8_192, 33], [8_192, 49]]);
    assert_eq!((found.fit, found.places.len()), (Fit::Corner, 1));
    let marked = with_block(&wide(40), [9_800, 0], [10_000, 40], [0, 255, 0]);
    let found = compare(&read(&wide(40)), &read(&marked), soon()).unwrap();
    assert_eq!((found.fit, found.size), (Fit::Same, [8_192, 33]));
    assert_eq!(found.places[0].min[1], 0);
    assert!(found.places[0].min[0].abs_diff(9_800 * 8_192 / 10_000) <= 1);
    let halved = RgbImage::from_fn(5_000, 20, |x, _| Rgb([(x * 2 / 50) as u8, 0, 0]));
    let found = compare(&read(&wide(40)), &read(&halved), soon()).unwrap();
    assert_eq!((found.fit, found.size), (Fit::Scaled, [5_000, 20]));
    assert_eq!(found.verdict, Verdict::Alike);
}

/// The screenshots of two versions of a page, one of which is too long for
/// all of it to be kept: what is on both is still at the same place.
#[test]
fn two_long_pages_line_up_to_their_ends() {
    let page = |high: u32| {
        RgbImage::from_fn(77, high, |x, y| {
            let inked = y < 8_000 && y / 9 % 3 == 0 && (x + y / 27 * 5) % 11 < 6;
            Rgb([if inked { 30 } else { 240 }; 3])
        })
    };
    let (long, short) = (read(&page(9_000)), read(&page(8_100)));
    let found = compare(&long, &short, soon()).unwrap();
    assert_eq!(found.covers, [[70, 8_192], [70, 7_373]]);
    let below = Place {
        min: [0, 7_373],
        max: [70, 8_192],
    };
    assert_eq!(found.places, [below]);
}

/// What is behind them shows through, so they are told apart by whichever
/// ground tells them best.
#[test]
fn a_hole_is_no_color() {
    let png = |pixel| {
        let image = RgbaImage::from_pixel(20, 20, image::Rgba(pixel));
        Picture::read(&samples::stored(&image, ImageFormat::Png)).unwrap()
    };
    let hole = png([0, 0, 0, 0]);
    for color in [[0, 0, 0, 255], [255, 255, 255, 255], [0, 0, 0, 60]] {
        let found = compare(&hole, &png(color), soon()).unwrap();
        assert_eq!((found.verdict, found.share), (Verdict::Differ, 1.0));
    }
}

#[test]
fn two_stills_can_be_the_same_themselves() {
    let still = |color| Picture::still(kind::MP4, ColorImage::filled([64, 36], color));
    let (a, b) = (still(Color32::RED), still(Color32::BLUE));
    assert_eq!(compare(&a, &a, soon()).unwrap().verdict, Verdict::Same);
    assert_eq!(compare(&a, &b, soon()).unwrap().verdict, Verdict::Differ);
}

#[test]
fn it_gives_up_when_its_time_is_over() {
    let garden = read(&garden(20, 20));
    let past = Instant::now() - Duration::from_millis(5);
    assert_eq!(compare(&garden, &garden, past), None);
}
