use super::*;
use crate::pictures::samples::{moving, stored};
use crate::pictures::{compare, kind};
use egui::{Color32, ColorImage};
use image::{ImageFormat, Rgba, RgbaImage};
use std::time::{Duration, Instant};

#[test]
fn a_share_is_told_as_finely_as_it_matters() {
    let told = [
        (0.0004, "Less than 0.1%"),
        (0.018, "1.8%"),
        (0.0994, "9.9%"),
        (0.0996, "10%"),
        (0.45, "45%"),
        (0.996, "Nearly all"),
        (1.0, "All"),
    ];
    for (part, words) in told {
        assert_eq!(share(part), words, "{part}");
    }
}

fn plain(red: u8) -> RgbaImage {
    RgbaImage::from_pixel(8, 8, Rgba([red, 0, 0, 255]))
}

/// What is said of `a` and `b` held against each other, of two files.
fn said(a: &Picture, b: &Picture) -> (String, Option<String>) {
    let found = compare(a, b, Instant::now() + Duration::from_secs(60));
    (differs([a, b], found.as_ref(), false), stills([a, b]))
}

#[test]
fn only_files_that_were_compared_whole_are_the_same_picture() {
    let read = |bytes: &[u8]| Picture::read(bytes).unwrap();
    let one = stored(&plain(200), ImageFormat::Png);
    let (differs, note) = said(&read(&one), &read(&stored(&plain(200), ImageFormat::Bmp)));
    assert!(differs.starts_with("The same picture, pixel for pixel."));
    assert_eq!(note, None);
    // The next frame of one is another.
    let [a, b] = [90, 10].map(|then| read(&moving(&[plain(200), plain(then)])));
    let first = "Only the first frame of each is compared.";
    let same = "What shows of the two is the same.";
    assert_eq!(said(&a, &b), (same.into(), Some(first.into())));
    // One moves now, and the other never did.
    let lone = read(&moving(&[plain(200)]));
    assert_eq!(said(&lone, &b), (same.into(), Some(first.into())));
    let mut copy = Picture::still(kind::PNG, ColorImage::filled([8, 8], Color32::RED));
    let note = stills([&copy, &lone]).unwrap();
    assert!(
        note.starts_with("A smaller copy of each is compared"),
        "{note}"
    );
    copy.more = Some(More::Sizes);
    let mut icon = lone.clone();
    icon.more = copy.more;
    let note = stills([&icon, &lone]).unwrap();
    assert_eq!(note, "Only one size of each is compared.");
    copy.more = Some(More::Moves);
    let note = stills([&copy, &b]).unwrap();
    assert!(note.starts_with("Only the first frame of each is compared, as a smaller"));
}

/// How large each is stands over it already.
#[test]
fn two_of_other_sizes_say_how_they_are_lined_up() {
    let of = |w, h| {
        let red = RgbaImage::from_pixel(w, h, Rgba([200, 0, 0, 255]));
        Picture::read(&stored(&red, ImageFormat::Png)).unwrap()
    };
    let told = |a: &Picture, b: &Picture| {
        let by = Instant::now() + Duration::from_secs(60);
        lie([a, b], &compare(a, b, by).unwrap())
    };
    assert_eq!(told(&of(80, 40), &of(80, 40)), None);
    let smaller = "They are compared at the smaller size.";
    assert_eq!(told(&of(80, 40), &of(160, 80)), Some(smaller));
    let corner = "Both start at the top left.";
    assert_eq!(told(&of(80, 40), &of(80, 60)), Some(corner));
    // A still says nothing of how large its file's picture is.
    let still = |w, h| {
        let red = ColorImage::filled([w, h], Color32::RED);
        Picture::still(kind::MP4, red)
    };
    assert_eq!(told(&still(80, 40), &still(160, 80)), None);
    assert_eq!(told(&still(80, 40), &still(80, 60)), Some(corner));
}

/// Two computers can make other stills of one video.
#[test]
fn one_file_shown_in_two_ways_differs_in_nothing_else() {
    let still = |color| Picture::still(kind::MP4, ColorImage::filled([8, 8], color));
    let told = |a: &Picture, b: &Picture| {
        let by = Instant::now() + Duration::from_secs(60);
        differs([a, b], compare(a, b, by).as_ref(), true)
    };
    let (red, blue) = (still(Color32::RED), still(Color32::BLUE));
    assert_eq!(told(&red, &red), "Nothing differs.");
    let shows = "Nothing differs but how each computer shows it.";
    assert_eq!(told(&red, &blue), shows);
}

/// Two that lack the same part look the same, which says nothing of what is
/// in their files.
#[test]
fn a_picture_that_is_cut_short_is_not_called_the_same_as_another() {
    let jpeg = stored(&plain(200), ImageFormat::Jpeg);
    let whole = Picture::read(&jpeg).unwrap();
    let cut = Picture::read(&jpeg[..jpeg.len() - 2]).unwrap();
    for pair in [[&cut, &cut], [&cut, &whole], [&whole, &cut]] {
        let same = "What shows of the two is the same.";
        assert_eq!(said(pair[0], pair[1]), (same.into(), None));
    }
    let told = |here, there| cut_short([here, there], "on Desk");
    let whole = Some(&whole);
    let short = Some(&cut);
    let one = |place| {
        format!(
            "The file {place} ends before its picture does, so part of the picture may be missing."
        )
    };
    assert_eq!(told(short, whole), Some(one("here")));
    assert_eq!(told(short, None), Some(one("here")));
    assert_eq!(told(whole, short), Some(one("on Desk")));
    assert_eq!(told(None, short), Some(one("on Desk")));
    let both = "Both files end before their pictures do, so part of each may be missing.";
    assert_eq!(told(short, short).as_deref(), Some(both));
    assert_eq!(told(whole, whole), None);
    assert_eq!(is(&cut), "a JPEG picture, 8 by 8, cut short");
}

#[test]
fn a_picture_that_is_only_kept_smaller_says_how_large_it_is() {
    let own = Picture::read(&stored(&plain(200), ImageFormat::Png)).unwrap();
    let sent = own.clone().of(own.kind);
    let one = |picture, kept, there| smaller(Some(picture), None, kept, there);
    assert_eq!(one(&own, 1.0, None), None);
    assert_eq!(one(&own, 0.997, None), None);
    let large = "The picture is shown at 91% of its size, as it is too large for more.";
    for there in [None, Some("Desk")] {
        assert_eq!(one(&own, 0.9102, there).as_deref(), Some(large));
    }
    let copy = "The picture is shown at 32% of its size, as Desk sent a smaller copy.";
    assert_eq!(one(&sent, 0.32, Some("Desk")).as_deref(), Some(copy));
    let made = "The picture is shown at 32% of its size, as this computer could only make a \
                smaller copy.";
    assert_eq!(one(&sent, 0.32, None).as_deref(), Some(made));
    let two = |compared| smaller(None, compared, 0.587, None).unwrap();
    let both = "Both are shown at 58% of their size, as they are too large for more.";
    assert_eq!(two(None), both);
    let by = Instant::now() + Duration::from_secs(60);
    let found = compare(&own, &own, by).unwrap();
    assert_eq!(two(Some(&found)), both);
    let scaled = Compared {
        fit: Fit::Scaled,
        ..found.clone()
    };
    let larger = "The larger one is shown at 58% of its size, as it is too large for more.";
    assert_eq!(two(Some(&scaled)), larger);
}

#[test]
fn a_video_without_a_still_says_who_makes_none() {
    let video = |why, there| {
        let kind = Some(kind::MP4);
        unshown(&Unshown { kind, why }, 2_000_000, there)
    };
    let none = "This is an MP4 video of 2.0 MB. This computer can't make a still of it.";
    assert_eq!(video(Why::NoStill, None), none);
    let theirs = "This is an MP4 video of 2.0 MB. Desk sent no still of it.";
    assert_eq!(video(Why::NoStill, Some("Desk")), theirs);
    let late = video(Why::Late, None);
    assert!(
        late.ends_with("took too long. Close this and open it again in a moment."),
        "{late}"
    );
}

#[test]
fn a_picture_that_is_one_of_several_is_said_to_be() {
    let mut picture = Picture::read(&stored(&plain(200), ImageFormat::Png)).unwrap();
    let mut told = |more| {
        picture.more = more;
        (is(&picture), moment(&picture))
    };
    let png = |part| format!("{part}a PNG picture, 8 by 8");
    assert_eq!(told(None), (png(""), None));
    let frame = (png("the first frame of "), Some("First frame"));
    assert_eq!(told(Some(More::Moves)), frame);
    let first = png("the first picture in ");
    assert_eq!(told(Some(More::Several)), (first, None));
    assert_eq!(told(Some(More::Sizes)), (png(""), None));
}
