use super::super::{Picture, samples};
use super::*;
use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::{ExtendedColorType, Rgba, RgbaImage};

fn plain(side: u32, red: u8) -> RgbaImage {
    RgbaImage::from_pixel(side, side, Rgba([red, 0, 0, 255]))
}

/// A PNG that says it has `frames`.
fn png_of(frames: u8) -> Vec<u8> {
    let mut said = b"acTL".to_vec();
    said.extend([0, 0, 0, frames, 0, 0, 0, 0]);
    let mut part = vec![0, 0, 0, 8];
    part.extend(&said);
    part.extend(samples::crc(&said).to_be_bytes());
    let mut png = samples::stored(&plain(8, 200), ImageFormat::Png);
    // After its head, which is as long in every PNG.
    png.splice(33..33, part);
    png
}

/// A WebP that shows `frames` one after the other.
fn webp_of(frames: &[RgbaImage]) -> Vec<u8> {
    let part = |name: &[u8], bytes: &[u8]| {
        let long = (bytes.len() as u32).to_le_bytes();
        [name, &long, bytes].concat()
    };
    let less = (frames[0].width() - 1) as u8;
    let sides = [less, 0, 0, less, 0, 0];
    let mut all = b"WEBP".to_vec();
    all.extend(part(b"VP8X", &[&[2, 0, 0, 0], &sides[..]].concat()));
    all.extend(part(b"ANIM", &[0; 6]));
    for frame in frames {
        let still = samples::stored(frame, ImageFormat::WebP);
        let where_and_how = [&[0; 6], &sides[..], &[100, 0, 0, 0]].concat();
        all.extend(part(b"ANMF", &[&where_and_how, &still[12..]].concat()));
    }
    part(b"RIFF", &all)
}

fn icon_of(sides: &[u32]) -> Vec<u8> {
    let frames = sides.iter().map(|side| {
        let image = plain(*side, 200);
        IcoFrame::as_png(&image, *side, *side, ExtendedColorType::Rgba8).unwrap()
    });
    let mut bytes = Vec::new();
    let frames: Vec<_> = frames.collect();
    IcoEncoder::new(&mut bytes).encode_images(&frames).unwrap();
    bytes
}

/// A TIFF whose only list of facts, one of nothing, says where the next is.
fn tiff_that_says(next: u8) -> Vec<u8> {
    let list = [&[1, 0], &[0; 12][..], &[next, 0, 0, 0]].concat();
    [b"II*\0\x08\0\0\0", &list[..]].concat()
}

#[test]
fn a_file_with_one_picture_has_nothing_besides() {
    use ImageFormat::*;
    for format in [Png, Jpeg, Gif, WebP, Bmp, Ico, Tiff] {
        let read = Picture::read(&samples::stored(&plain(8, 200), format)).unwrap();
        assert_eq!(read.more, None, "{format:?}");
        assert!(read.whole(), "{format:?}");
    }
    for bytes in [samples::moving(&[plain(8, 200)]), png_of(1), icon_of(&[8])] {
        assert_eq!(more_in(&bytes), None);
        assert!(Picture::read(&bytes).unwrap().whole());
    }
    assert_eq!(more_in(&tiff_that_says(0)), None);
    assert_eq!(more_in(b"no picture"), None);
}

#[test]
fn what_else_a_file_has_is_told_and_its_first_picture_shows() {
    let frames = [plain(8, 200), plain(8, 90)];
    for (bytes, facts) in [
        (samples::moving(&frames), "8 × 8 GIF, first frame"),
        (png_of(2), "8 × 8 PNG, first frame"),
        (webp_of(&frames), "8 × 8 WebP, first frame"),
    ] {
        let read = Picture::read(&bytes).unwrap();
        assert_eq!((read.more, &*read.facts()), (Some(More::Moves), facts));
        assert!(read.exact() && !read.whole(), "{facts}");
        let red = read.pixels.largest()[(4, 4)].r();
        assert!(red.abs_diff(200) < 5, "{facts}: {red}");
    }
    let icon = Picture::read(&icon_of(&[16, 48, 32])).unwrap();
    assert_eq!(icon.more, Some(More::Sizes));
    assert_eq!(icon.facts(), "48 × 48 icon");
    assert_eq!(more_in(&tiff_that_says(90)), Some(More::Several));
}

/// Two that start alike aren't the same for that.
#[test]
fn files_that_move_are_the_same_only_as_far_as_they_show() {
    let moving = |then| Picture::read(&samples::moving(&[plain(8, 200), plain(8, then)]));
    let [a, b] = [moving(90).unwrap(), moving(10).unwrap()];
    assert!(a.same_as(&b) && !a.whole() && !b.whole());
}

/// Whatever becomes of a file, looking for more in it ends.
#[test]
fn a_file_cut_short_or_damaged_is_gone_through_to_its_end() {
    let frames = [plain(8, 200), plain(8, 90)];
    let files = [
        samples::moving(&frames),
        png_of(2),
        webp_of(&frames),
        icon_of(&[8, 16]),
        tiff_that_says(90),
    ];
    for whole in files {
        assert!(more_in(&whole).is_some());
        for at in 0..whole.len() {
            let _ = more_in(&whole[..at]);
            for to in [0, 0x7f, 0xff] {
                let mut bytes = whole.clone();
                bytes[at] = to;
                let _ = more_in(&bytes);
            }
        }
    }
}
