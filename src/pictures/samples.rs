//! Pictures for the tests, made as they run.

use image::codecs::gif::{GifEncoder, Repeat};
use image::{DynamicImage, Frame, ImageFormat, RgbImage, Rgba, RgbaImage};
use std::io::Cursor;

pub mod video;

/// A picture whose quarters have these colours, in the order they are read.
pub fn quarters([wide, high]: [u32; 2], colors: [[u8; 3]; 4]) -> RgbaImage {
    RgbaImage::from_fn(wide, high, |x, y| {
        let at = usize::from(x >= wide / 2) + 2 * usize::from(y >= high / 2);
        let [r, g, b] = colors[at];
        Rgba([r, g, b, 255])
    })
}

/// `image` as a file of `format`.
pub fn stored(image: &RgbaImage, format: ImageFormat) -> Vec<u8> {
    let mut image = DynamicImage::ImageRgba8(image.clone());
    if format == ImageFormat::Jpeg {
        image = DynamicImage::ImageRgb8(image.into_rgb8());
    }
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

/// `image` as a PNG.
pub fn png(image: &RgbImage) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Png).unwrap();
    bytes.into_inner()
}

/// A GIF that shows `frames` one after the other, over and over.
pub fn moving(frames: &[RgbaImage]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut gif = GifEncoder::new(&mut bytes);
    gif.set_repeat(Repeat::Infinite).unwrap();
    let frames = frames.iter().cloned().map(Frame::new);
    gif.encode_frames(frames).unwrap();
    drop(gif);
    bytes
}

/// `image` as a JPEG whose file says how the camera was held.
pub fn held(image: &RgbaImage, exif: u8) -> Vec<u8> {
    let bytes = stored(image, ImageFormat::Jpeg);
    let mut said = b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01".to_vec();
    said.extend([0, exif, 0, 0, 0, 0, 0, 0]);
    let mut all = bytes[..2].to_vec();
    all.extend([0xff, 0xe1]);
    all.extend((said.len() as u16 + 2).to_be_bytes());
    all.extend(said);
    all.extend(&bytes[2..]);
    all
}

/// The start of a PNG that says it is so large.
pub fn png_that_says(wide: u32, high: u32) -> Vec<u8> {
    png_with(wide, high, [8, 6])
}

/// The same with so many bits a colour, and the number PNG has for which
/// colours a pixel has.
pub fn png_with(wide: u32, high: u32, colors: [u8; 2]) -> Vec<u8> {
    let mut head = b"IHDR".to_vec();
    head.extend(wide.to_be_bytes());
    head.extend(high.to_be_bytes());
    head.extend(colors);
    head.extend([0; 3]);
    let mut all = b"\x89PNG\r\n\x1a\n\0\0\0\x0d".to_vec();
    all.extend(&head);
    all.extend(crc(&head).to_be_bytes());
    all.extend(b"\0\0\0\0IDAT\x35\xaf\x06\x1e");
    all
}

/// The sum a PNG ends each of its parts with.
pub fn crc(bytes: &[u8]) -> u32 {
    let step = |mut c: u32, b: &u8| {
        c ^= u32::from(*b);
        for _ in 0..8 {
            c = match c & 1 {
                1 => c >> 1 ^ 0xedb8_8320,
                _ => c >> 1,
            };
        }
        c
    };
    !bytes.iter().fold(!0, step)
}
