//! A picture's file read into pixels. The file may come from another
//! computer and be made to do harm, so a decoder starts only once the size
//! the file gives itself is known to fit the limits, one runs at a time so
//! that they are the limits of all of them together, and one that panics
//! says no more than that the file is damaged.

use super::colors::Colors;
use super::kind::{Kind, read_here};
use super::shrink::shrunk;
use super::{MAX_PIXELS, Unread, pixels, shown_size};
use egui::{Color32, ColorImage};
use image::metadata::Orientation;
use image::{ColorType, DynamicImage, ImageDecoder, ImageError, ImageReader, Limits};
use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, PoisonError};

/// Memory for one picture's pixels while it is read: `MAX_PIXELS` with a
/// byte for each colour and one for how far each lets through what is behind
/// it.
const MAX_DECODED: u64 = 256 * 1024 * 1024;

/// Which picture it is, whatever its file is: a number worked out of its
/// size, every pixel and what its colours mean, before any of them is made
/// to fit the window.
pub(super) type Digest = [u8; 32];

pub(super) struct Decoded {
    pub kind: Kind,
    /// The right way up, as large as `shown_size` has it.
    pub image: ColorImage,
    /// As wide and high as the file has it.
    pub size: [u32; 2],
    pub see_through: bool,
    pub digest: Digest,
}

/// Held while a picture is decoded.
static TURN: Mutex<()> = Mutex::new(());

pub(super) fn decode(bytes: &[u8], wanted: &dyn Fn() -> bool) -> Result<Decoded, Unread> {
    let (kind, format) = read_here(bytes).ok_or(Unread::NotOne)?;
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    // A large one takes a second or two, and the next may be wanted.
    if !wanted() {
        return Err(Unread::Unwanted);
    }
    let read = catch_unwind(AssertUnwindSafe(|| {
        let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
        reader.limits(limits());
        let mut decoder = reader.into_decoder().map_err(why)?;
        let pixels = pixels(decoder.dimensions().into());
        // With more than eight bits a colour, `eight_bits` makes them anew
        // while the others are still there.
        let anew = if is_deep(decoder.color_type()) { 4 } else { 0 };
        let takes = decoder.total_bytes().saturating_add(anew * pixels);
        if pixels > MAX_PIXELS || takes > MAX_DECODED {
            return Err(Unread::TooLarge);
        }
        if pixels == 0 {
            return Err(Unread::Damaged);
        }
        // Without its orientation a picture still shows, if on its side.
        let turned = decoder.orientation().unwrap_or(Orientation::NoTransforms);
        let profile = decoder.icc_profile().ok().flatten();
        let colors = profile.and_then(|profile| Colors::of(&profile));
        let read = DynamicImage::from_decoder(decoder).map_err(why)?;
        Ok(ready(kind, read, turned, colors))
    }));
    read.unwrap_or(Err(Unread::Damaged))
}

/// How wide and high the picture is that `bytes` start with, the right way
/// up. None where they are too few to say.
pub(super) fn sides(bytes: &[u8]) -> Option<[u32; 2]> {
    let (_, format) = read_here(bytes)?;
    let read = catch_unwind(AssertUnwindSafe(|| {
        let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
        reader.limits(limits());
        let mut decoder = reader.into_decoder().ok()?;
        let (wide, high) = decoder.dimensions();
        let turned = decoder.orientation().unwrap_or(Orientation::NoTransforms);
        Some(upright_size([wide, high], turned))
    }));
    read.ok().flatten()
}

/// Whether it has more than eight bits a colour.
fn is_deep(color: ColorType) -> bool {
    color.bytes_per_pixel() > color.channel_count()
}

fn limits() -> Limits {
    let mut limits = Limits::default();
    // The longest side a JPEG can have. A side alone costs nothing.
    limits.max_image_width = Some(65_535);
    limits.max_image_height = Some(65_535);
    limits.max_alloc = Some(MAX_DECODED);
    limits
}

fn why(e: ImageError) -> Unread {
    match e {
        ImageError::Limits(_) => Unread::TooLarge,
        // A kind of file this app reads, stored in a way it doesn't.
        ImageError::Unsupported(_) => Unread::NotOne,
        _ => Unread::Damaged,
    }
}

/// `read` made to fit, turned as its file says it was held, and in a
/// screen's colours.
fn ready(
    kind: Kind,
    read: DynamicImage,
    turned: Orientation,
    mut colors: Option<Colors>,
) -> Decoded {
    let size = [read.width(), read.height()];
    let full = size.map(|side| side as usize);
    // Two files with sixteen bits a colour can differ in what the eight
    // that show don't tell.
    let mut digest = blake3::Hasher::new();
    if is_deep(read.color()) {
        digest.update(read.as_bytes());
    }
    digest.update(&size[0].to_le_bytes());
    digest.update(&[turned.to_exif()]);
    if let Some(colors) = &colors {
        digest.update(colors.means());
    }
    let mut see_through = false;
    let mut line = vec![[0; 4]; full[0]];
    let read = eight_bits(read);
    let image = shrunk(full, shown_size(full), |y, row| {
        fill(&read, y, &mut line);
        digest.update(line.as_flattened());
        if let Some(colors) = &mut colors {
            colors.show(&mut line);
        }
        for (to, [r, g, b, a]) in row.iter_mut().zip(&line) {
            see_through |= *a < 255;
            *to = Color32::from_rgba_unmultiplied(*r, *g, *b, *a);
        }
    });
    let image = upright(image, turned);
    Decoded {
        kind,
        image,
        size: upright_size(size, turned),
        see_through,
        digest: *digest.finalize().as_bytes(),
    }
}

/// With a byte for each colour, whichever way it had them.
fn eight_bits(read: DynamicImage) -> DynamicImage {
    use DynamicImage::{ImageLuma8, ImageLumaA8, ImageRgb8, ImageRgba8};
    match read {
        ImageLuma8(_) | ImageLumaA8(_) | ImageRgb8(_) | ImageRgba8(_) => read,
        other => ImageRgba8(other.into_rgba8()),
    }
}

/// Row `y` of `read`, which `eight_bits` made, as red, green, blue and how
/// much of what is behind it a pixel hides. One that hides nothing has no
/// colour: what its file says of it never shows, and tools change it as
/// they please.
fn fill(read: &DynamicImage, y: usize, line: &mut [[u8; 4]]) {
    let bytes = read.as_bytes();
    let each = usize::from(read.color().bytes_per_pixel());
    let row = &bytes[y * line.len() * each..][..line.len() * each];
    for (to, from) in line.iter_mut().zip(row.chunks_exact(each)) {
        *to = match *from {
            [l] => [l, l, l, 255],
            [_, 0] | [_, _, _, 0] => [0; 4],
            [l, a] => [l, l, l, a],
            [r, g, b] => [r, g, b, 255],
            [r, g, b, a] => [r, g, b, a],
            _ => [0; 4],
        };
    }
}

fn upright_size([wide, high]: [u32; 2], turned: Orientation) -> [u32; 2] {
    match on_its_side(turned) {
        true => [high, wide],
        false => [wide, high],
    }
}

fn on_its_side(turned: Orientation) -> bool {
    use Orientation::*;
    matches!(
        turned,
        Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH
    )
}

/// `image` turned as `turned` says.
fn upright(image: ColorImage, turned: Orientation) -> ColorImage {
    use Orientation::*;
    if turned == NoTransforms {
        return image;
    }
    let [w, h] = image.resolution();
    let to = if on_its_side(turned) { [h, w] } else { [w, h] };
    // Where each pixel of the turned picture is in the file's.
    let from = |x: usize, y: usize| match turned {
        NoTransforms => (x, y),
        Rotate90 => (y, h - 1 - x),
        Rotate180 => (w - 1 - x, h - 1 - y),
        Rotate270 => (w - 1 - y, x),
        FlipHorizontal => (w - 1 - x, y),
        FlipVertical => (x, h - 1 - y),
        Rotate90FlipH => (y, x),
        Rotate270FlipH => (w - 1 - y, h - 1 - x),
    };
    let rows = (0..to[1]).flat_map(|y| (0..to[0]).map(move |x| (x, y)));
    let pixels = rows.map(|(x, y)| {
        let (x, y) = from(x, y);
        image.pixels()[y * w + x]
    });
    ColorImage::new(to, pixels.collect())
}

#[cfg(test)]
#[path = "decode_tests.rs"]
mod tests;
