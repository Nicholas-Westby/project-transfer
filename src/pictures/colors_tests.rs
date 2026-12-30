use super::super::{Picture, Verdict, compare, samples};
use super::*;
use egui::Color32;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::tiff::TiffEncoder;
use image::codecs::webp::WebPEncoder;
use image::{ExtendedColorType, ImageEncoder, Rgb, RgbImage, Rgba, RgbaImage};
use std::io::Cursor;
use std::time::{Duration, Instant};

/// A red as a phone's photo and as a page on the web have it.
const PHONE: [u8; 3] = [189, 56, 59];
const WEB: [u8; 3] = [205, 38, 52];

fn plain(color: [u8; 3]) -> RgbImage {
    RgbImage::from_pixel(128, 128, Rgb(color))
}

fn phone() -> Vec<u8> {
    ColorProfile::new_display_p3().encode().unwrap()
}

/// What `made` writes of `image`, with `profile` in it.
fn with<E: ImageEncoder>(mut made: E, image: &RgbImage, profile: Vec<u8>) {
    made.set_icc_profile(profile).unwrap();
    let (wide, high) = image.dimensions();
    let rgb = ExtendedColorType::Rgb8;
    made.write_image(image, wide, high, rgb).unwrap();
}

fn png(image: &RgbImage, profile: Vec<u8>) -> Picture {
    let mut bytes = Vec::new();
    with(PngEncoder::new(&mut bytes), image, profile);
    Picture::read(&bytes).unwrap()
}

fn first(picture: &Picture) -> [u8; 4] {
    picture.pixels.largest().pixels()[0].to_array()
}

fn near([r, g, b, a]: [u8; 4], want: [u8; 3]) -> bool {
    a == 255 && [r, g, b].iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 3)
}

fn verdict(a: &Picture, b: &Picture) -> Verdict {
    let by = Instant::now() + Duration::from_secs(60);
    compare(a, b, by).unwrap().verdict
}

#[test]
fn a_photo_shows_in_the_colours_its_file_means() {
    let photo = plain(PHONE);
    let mut files = [const { Vec::new() }; 4];
    let [a, b, c, d] = &mut files;
    with(PngEncoder::new(a), &photo, phone());
    with(JpegEncoder::new_with_quality(b, 100), &photo, phone());
    with(WebPEncoder::new_lossless(c), &photo, phone());
    with(TiffEncoder::new(Cursor::new(d)), &photo, phone());
    for (bytes, name) in files.iter().zip(["PNG", "JPEG", "WebP", "TIFF"]) {
        let shown = first(&Picture::read(bytes).unwrap());
        assert!(near(shown, WEB), "{name}: {shown:?}");
    }
}

/// Saved for the web it is hardly another picture, and by the same numbers
/// without what they mean it is.
#[test]
fn two_pictures_compare_by_what_their_colours_mean() {
    let photo = png(&plain(PHONE), phone());
    assert_eq!(verdict(&photo, &png(&plain(PHONE), phone())), Verdict::Same);
    let web = Picture::read(&samples::png(&plain(WEB))).unwrap();
    assert_eq!(verdict(&photo, &web), Verdict::Alike);
    let bare = Picture::read(&samples::png(&plain(PHONE))).unwrap();
    assert_eq!(verdict(&photo, &bare), Verdict::Differ);
}

/// Much of what is saved says that its colours are a screen's. They stay as
/// they are, or it would differ from a copy that doesn't say so.
#[test]
fn a_picture_with_a_screens_colours_keeps_them() {
    let screen = ColorProfile::new_srgb().encode().unwrap();
    assert!(Colors::of(&screen).is_none());
    let said = png(&plain(PHONE), screen);
    let bare = Picture::read(&samples::png(&plain(PHONE))).unwrap();
    assert_eq!(first(&said), first(&bare));
    assert_eq!(verdict(&said, &bare), Verdict::Same);
}

#[test]
fn a_profile_that_makes_no_sense_changes_nothing() {
    let cut = phone()[..200].to_vec();
    for profile in [Vec::new(), vec![7; 4_000], cut] {
        assert!(Colors::of(&profile).is_none());
        let shown = first(&png(&plain(PHONE), profile));
        assert_eq!(shown[..3], PHONE);
    }
    // Of greys, on a picture in colour.
    let grey = ColorProfile::new_gray_with_gamma(1.8).encode().unwrap();
    assert!(Colors::of(&grey).is_none());
}

#[test]
fn what_shows_through_a_picture_stays() {
    let [r, g, b] = PHONE;
    let half = RgbaImage::from_fn(8, 8, |x, _| match x {
        0 => Rgba([r, g, b, 0]),
        _ => Rgba([r, g, b, 128]),
    });
    let mut bytes = Vec::new();
    let mut made = PngEncoder::new(&mut bytes);
    made.set_icc_profile(phone()).unwrap();
    let rgba = ExtendedColorType::Rgba8;
    made.write_image(&half, 8, 8, rgba).unwrap();
    let read = Picture::read(&bytes).unwrap();
    assert!(read.see_through);
    let pixels = read.pixels.largest().pixels();
    assert_eq!(pixels[0], Color32::TRANSPARENT);
    let [r, g, b] = WEB;
    let want = Color32::from_rgba_unmultiplied(r, g, b, 128);
    let off = pixels[1].to_array().into_iter().zip(want.to_array());
    assert!(off.clone().all(|(a, b)| a.abs_diff(b) <= 2), "{off:?}");
}
