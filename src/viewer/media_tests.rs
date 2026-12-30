use super::*;
use crate::pictures::samples::{moving, png, png_that_says, stored};
use image::{ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};

fn part(bytes: &[u8], size: usize) -> FilePart {
    FilePart {
        size: size as u64,
        mtime_ms: 5,
        bytes: bytes.to_vec(),
    }
}

fn whole(bytes: &[u8]) -> FilePart {
    part(bytes, bytes.len())
}

fn red() -> Vec<u8> {
    png(&RgbImage::from_pixel(40, 30, Rgb([200, 0, 0])))
}

fn why(got: &Got) -> (Option<&'static str>, Why) {
    match &got.pane.body {
        Body::Unshown(Unshown { kind, why }) => (kind.map(|k| k.name), *why),
        other => panic!("something shows: {other:?}"),
    }
}

#[test]
fn a_whole_picture_shows_and_its_bytes_are_let_go() {
    let got = Got::of(whole(&red()));
    let Body::Picture(picture) = &got.pane.body else {
        panic!("no picture: {got:?}");
    };
    assert_eq!(picture.facts(), "40 × 30 PNG");
    assert!(got.bytes.is_empty() && got.whole.is_some());
    assert_eq!((got.pane.size, got.pane.cut), (red().len() as u64, false));
}

#[test]
fn a_file_that_does_not_show_says_what_it_is_and_why() {
    let cases: [(&[u8], usize, Option<&str>, Why); 6] = [
        (
            b"PK\x03\x04\x00\x00",
            6,
            Some("ZIP archive"),
            Why::NoPicture,
        ),
        (b"\x00\x01\x02", 3, None, Why::NoPicture),
        (
            b"\0\0\0\x18ftypmp42\0\0",
            900,
            Some("MP4 video"),
            Why::NoStill,
        ),
        (&red()[..60], 60, Some("PNG"), Why::Damaged),
        // Only its start was read.
        (&red()[..60], 90_000_000, Some("PNG"), Why::TooLarge),
        (
            &png_that_says(20_000, 20_000),
            0,
            Some("PNG"),
            Why::TooLarge,
        ),
    ];
    for (bytes, size, kind, what) in cases {
        let got = Got::of(part(bytes, size.max(bytes.len())));
        assert_eq!(why(&got), (kind, what));
        assert!(!got.pane.cut, "it isn't said to show in part");
    }
}

#[test]
fn a_still_takes_the_place_of_what_only_the_system_shows() {
    let video = Got::of(part(b"\0\0\0\x18ftypmp42\0\0", 900));
    let kind = video.lacks_still().unwrap();
    assert_eq!(kind.name, "MP4 video");
    assert_eq!(why(&video.clone().with(None)).1, Why::NoStill);
    assert_eq!(why(&video.clone().from_older()).1, Why::Older);
    let still = Picture::still(kind, egui::ColorImage::filled([8, 8], egui::Color32::RED));
    let shown = video.with(Some(still));
    assert!(matches!(&shown.pane.body, Body::Picture(p) if !p.whole()));
    assert_eq!(shown.lacks_still(), None);
    // Nothing would show of these either.
    for bytes in [&b"PK\x03\x04\x00\x00"[..], &red()[..60], b"text"] {
        let got = Got::of(whole(bytes));
        assert_eq!(got.lacks_still(), None);
        assert_eq!(got.clone().from_older().pane, got.pane);
    }
}

/// It takes memory by its pixels, however few bytes it comes in.
#[test]
fn a_picture_with_more_pixels_than_are_wanted_is_too_large() {
    let red = whole(&red());
    let small = Got::within(red.clone(), 40 * 30);
    assert!(matches!(small.pane.body, Body::Picture(_)));
    let large = Got::within(red, 40 * 30 - 1);
    assert_eq!(why(&large), (Some("PNG"), Why::TooLarge));
    // A text has none, whatever it starts with.
    let text = Got::within(
        whole(b"BM is short for a benchmark, and this for a text."),
        1,
    );
    assert!(matches!(text.pane.body, Body::Text(_)));
}

/// One that lacks a still can have one another time or once it is asked for.
#[test]
fn what_lacks_a_still_says_why() {
    let video = Got::of(part(b"\0\0\0\x18ftypmp42\0\0", 900));
    for reason in [Why::Unasked, Why::Late] {
        let lacks = video.clone().lacking(reason);
        assert_eq!(why(&lacks), (Some("MP4 video"), reason));
        assert!(lacks.lacks_still().is_some());
    }
}

fn sent(png: Vec<u8>, sides: Option<[u32; 2]>) -> Option<Picture> {
    let still = StillPart {
        sides,
        cut_short: false,
        png,
    };
    still_from(still, kind::MP4)
}

/// It lays out what shows, and a difference is measured by it.
#[test]
fn the_size_that_another_computer_gives_a_still_has_to_be_possible() {
    let still = png(&RgbImage::from_pixel(64, 36, Rgb([200, 0, 0])));
    let of = |sides| sent(still.clone(), sides).unwrap();
    // Made as small as it is, up to twice, and rounded each time. A system
    // makes stills of pictures that are too large for this app too.
    for [wide, high] in [
        [1920, 1080],
        [1918, 1080],
        [1920, 1083],
        [64, 36],
        [19_200, 10_800],
    ] {
        let picture = of(Some([wide, high]));
        assert_eq!(picture.facts(), format!("{wide} × {high} MP4 video"));
    }
    for odd in [
        [36, 64],
        [1920, 1200],
        [32, 18],
        [0, 0],
        [u32::MAX, u32::MAX],
    ] {
        let picture = of(Some(odd));
        assert_eq!(picture.facts(), "MP4 video", "{odd:?}");
        assert_eq!(picture.sides(), [64, 36], "{odd:?}");
    }
    assert_eq!(of(None).facts(), "MP4 video");
    // A line of one pixel is as wide in every size.
    let line = png(&RgbImage::from_pixel(1, 1_280, Rgb([200, 0, 0])));
    assert_eq!(sent(line, Some([1, 5_000])).unwrap().size, Some([1, 5_000]));
}

/// Any other kind would have a decoder of the other computer's choosing.
#[test]
fn a_still_from_another_computer_is_a_png_or_none() {
    let image = RgbaImage::from_pixel(8, 8, Rgba([200, 0, 0, 255]));
    assert!(sent(stored(&image, ImageFormat::Png), None).is_some());
    use ImageFormat::*;
    for other in [Jpeg, Gif, WebP, Bmp, Ico, Tiff] {
        assert!(sent(stored(&image, other), None).is_none(), "{other:?}");
    }
    assert!(sent(b"a text".to_vec(), None).is_none());
}

#[test]
fn a_still_of_a_file_that_is_cut_short_is_told_from_its_file() {
    let still = StillPart {
        sides: None,
        cut_short: true,
        png: red(),
    };
    let still = still_from(still, kind::JPEG).unwrap();
    assert!(still.cut_short && still.is_still());
    assert_eq!(still.facts(), "JPEG, cut short");
}

/// A still of it is one frame, whatever computer made it.
#[test]
fn a_still_of_what_moves_says_that_there_is_more() {
    let frame = |red| RgbaImage::from_pixel(8, 8, Rgba([red, 0, 0, 255]));
    let large = Got::of(part(&moving(&[frame(200), frame(90)]), 90_000_000));
    let kind = large.lacks_still().unwrap();
    let still = Picture::still(kind, egui::ColorImage::filled([8, 8], egui::Color32::RED));
    let shown = large.with(Some(still.sized(Some([8, 8]))));
    assert!(matches!(&shown.pane.body, Body::Picture(p) if p.facts() == "8 × 8 GIF, first frame"));
}

#[test]
fn only_a_picture_that_fits_is_worth_all_of_its_file() {
    let most = 10_000;
    let start = &red()[..60];
    assert!(worth_all(&part(start, 9_000), most));
    assert!(!worth_all(&part(start, 10_001), most), "too large a file");
    assert!(!worth_all(&whole(&red()), most), "it is all here");
    let huge = png_that_says(20_000, 20_000);
    assert!(!worth_all(&part(&huge, 9_000), most), "too many pixels");
    let video = b"\0\0\0\x18ftypmp42\0\0";
    assert!(!worth_all(&part(video, 9_000), most), "not a picture");
    // A bitmap starts with these letters, and so does this text.
    let text = b"BMX tracks near the shed: none so far, and none planned.";
    assert!(!worth_all(&part(text, 9_000), most), "a text");
    assert!(matches!(Got::of(whole(text)).pane.body, Body::Text(_)));
}

#[test]
fn files_that_are_no_text_are_the_same_only_if_all_of_them_was_read() {
    let zip = |last| Got::of(whole(&[b'P', b'K', 3, 4, 0, last]));
    assert_eq!(zip(1).alike(&zip(1)), Some(Alike::Bytes));
    assert_eq!(zip(1).alike(&zip(2)), None);
    let start = Got::of(part(b"PK\x03\x04\x00\x01", 900));
    assert_eq!(start.alike(&start), None);
    // A text and a file that is none have nothing to line up.
    assert_eq!(Got::of(whole(b"")).alike(&zip(1)), None);
}
