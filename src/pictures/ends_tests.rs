use super::super::{Picture, samples};
use super::*;
use ImageFormat::Jpeg;
use image::imageops::crop_imm;
use image::{Rgba, RgbaImage};

/// A picture with a grain, which takes up most of its file.
fn grain() -> RgbaImage {
    let mut seed = 7u32;
    RgbaImage::from_fn(24, 16, |x, y| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let n = (seed >> 27) as u8;
        Rgba([x as u8 * 8 + n, y as u8 * 12 + n, 90 + n, 255])
    })
}

/// A TIFF whose picture is in two JPEGs, one below the other, behind the
/// list of facts that says so.
fn tiff_of_jpegs(little: bool) -> Vec<u8> {
    let half = |y| crop_imm(&grain(), 0, y, 24, 8).to_image();
    let [a, b] = [0, 8].map(|y| samples::stored(&half(y), ImageFormat::Jpeg));
    let two = |n: usize| match little {
        true => (n as u16).to_le_bytes(),
        false => (n as u16).to_be_bytes(),
    };
    let four = |n: usize| match little {
        true => (n as u32).to_le_bytes(),
        false => (n as u32).to_be_bytes(),
    };
    // What has no room in the list follows it, and the pixels that.
    let more = 8 + 2 + 9 * 12 + 4;
    let pixels = more + 24;
    let fact = |name, long, many, says| {
        let kind = if long == 2 { 3 } else { 4 };
        let held = match (long, many) {
            (2, 1) => [two(says), [0; 2]].concat(),
            _ => four(says).to_vec(),
        };
        [&two(name)[..], &two(kind), &four(many), &held].concat()
    };
    let list = [
        fact(256, 4, 1, 24),
        fact(257, 4, 1, 16),
        fact(258, 2, 3, more),
        fact(259, 2, 1, 7),
        fact(262, 2, 1, 2),
        fact(273, 4, 2, more + 8),
        fact(277, 2, 1, 3),
        fact(278, 4, 1, 8),
        fact(279, 4, 2, more + 16),
    ];
    let bits = [two(8), two(8), two(8), [0; 2]].concat();
    let pieces = [pixels, pixels + a.len(), a.len(), b.len()].map(four);
    let start = if little { b"II" } else { b"MM" };
    let head = [&start[..], &two(42), &four(8), &two(list.len())].concat();
    let after = [&four(0)[..], &bits, &pieces.concat(), &a, &b].concat();
    [head, list.concat(), after].concat()
}

/// Wherever a copy of it broke off, it doesn't show, or all of it does, or
/// it says that a part is missing.
#[test]
fn a_file_cut_anywhere_never_passes_for_all_of_a_picture() {
    use ImageFormat::*;
    let plain = [Png, Jpeg, Gif, WebP, Bmp, Ico, Tiff];
    let plain = plain.map(|format| (format!("{format:?}"), samples::stored(&grain(), format)));
    let tiffs = [true, false].map(|little| (format!("{little}"), tiff_of_jpegs(little)));
    let mut cut_short = Vec::new();
    for (name, whole) in plain.into_iter().chain(tiffs) {
        let all = Picture::read(&whole).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(all.whole() && !all.cut_short, "{name}");
        let mut some = false;
        for at in 0..whole.len() {
            if let Ok(part) = Picture::read(&whole[..at]) {
                assert!(part.cut_short || part.same_as(&all), "{name} at {at}");
                some |= part.cut_short;
            }
        }
        if some {
            cut_short.push(name);
        }
    }
    assert_eq!(cut_short, ["Jpeg", "true", "false"]);
}

#[test]
fn a_picture_that_is_cut_short_is_the_same_as_no_other() {
    let jpeg = samples::stored(&grain(), Jpeg);
    let cut = Picture::read(&jpeg[..jpeg.len() - 2]).unwrap();
    assert_eq!(cut.facts(), "24 × 16 JPEG, cut short");
    assert!(!cut.exact() && !cut.whole() && !cut.is_still());
    assert!(!cut.same_as(&cut));
    assert!(!cut.same_as(&Picture::read(&jpeg).unwrap()));
}

fn part(mark: u8, holds: &[u8]) -> Vec<u8> {
    let long = (holds.len() as u16 + 2).to_be_bytes();
    [&[0xff, mark], &long[..], holds].concat()
}

/// A camera's small copy of its picture has an end mark of its own, and any
/// other part may have the two bytes by chance. One that shows bit by bit
/// has several runs of pixels with parts between them.
#[test]
fn only_a_mark_after_the_last_pixels_ends_a_jpeg() {
    let pixels = b"\x12\xff\0\x34\xff\xd0\x56\xff\xd7\x78";
    let run = [&part(0xda, &[1, 1, 0, 0, 63, 0])[..], pixels].concat();
    let mut file = vec![0xff, 0xd8];
    file.extend(part(0xe1, b"Exif\0\0\xff\xd8\x07\xff\xd9"));
    file.extend(&run);
    file.extend(part(0xc4, b"\0\xff\xd9"));
    file.extend(&run);
    for cut in 0..=file.len() {
        assert_eq!(end_of_jpeg(&file[..cut]), None, "{cut}");
    }
    let long = file.len();
    for end in [&b"\xff\xd9"[..], b"\xff\xff\xd9", b"\xff\xd9 and more"] {
        let whole = [&file[..], end].concat();
        let at = end_of_jpeg(&whole).unwrap();
        assert_eq!(whole[at..at + 2], [0xff, 0xd9]);
        assert!(at >= long);
    }
}
