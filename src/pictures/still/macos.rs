//! The still that macOS makes of a file: Quick Look's, as Finder shows it.
//! Processes of the system's own read the file, which may do nothing else,
//! so one made to break a decoder doesn't break this app. The system keeps
//! each still in its cache of thumbnails, as it does Finder's, also once the
//! file is gone, and there is no way to have it not do so.

use super::super::{Kind, Sort};
use super::{Late, WAIT, longest};
use block2::RcBlock;
use egui::{Color32, ColorImage};
use objc2::AnyThread as _;
use objc2::rc::autoreleasepool;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
    CGImageByteOrderInfo, kCGColorSpaceSRGB,
};
use objc2_foundation::{NSError, NSURL};
use objc2_quick_look_thumbnailing::{
    QLThumbnailGenerationRequest, QLThumbnailGenerationRequestRepresentationTypes as Types,
    QLThumbnailGenerator, QLThumbnailRepresentation,
};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

pub(super) const APART: bool = true;

/// Quick Look goes by a file's name: a video called `notes.txt` comes back
/// as a page with its bytes for letters.
pub(super) fn takes(path: &Path, kind: Kind) -> bool {
    kind.is_in_the_name_of(path)
}

pub(super) fn made(path: &Path, sort: Sort) -> Result<Option<ColorImage>, Late> {
    // What the system hands out on the way goes as this returns: the thread
    // has no loop of its own that would see to it.
    autoreleasepool(|_| quick_look(path, sort))
}

fn quick_look(path: &Path, sort: Sort) -> Result<Option<ColorImage>, Late> {
    let Some(url) = NSURL::from_file_path(path) else {
        return Ok(None);
    };
    let (done, made) = mpsc::channel();
    let take = move |still: *mut QLThumbnailRepresentation, _: *mut NSError| {
        // The error has the file's name in it, so nobody reads that. A panic
        // must not get out: what calls this isn't Rust.
        let read = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: null, or an object that lives for this call.
            let image = unsafe { still.as_ref()?.CGImage() };
            pixels(&image, sort)
        }));
        let _ = done.send(read.ok().flatten());
    };
    let side = f64::from(longest(sort));
    // SAFETY: an address, plain values and a block that may be called on any
    // thread, as all it holds is a sender. The system keeps the block for as
    // long as it may call it.
    unsafe {
        let request =
            QLThumbnailGenerationRequest::initWithFileAtURL_size_scale_representationTypes(
                QLThumbnailGenerationRequest::alloc(),
                &url,
                CGSize::new(side, side),
                1.0,
                Types::Thumbnail,
            );
        let maker = QLThumbnailGenerator::sharedGenerator();
        maker.generateBestRepresentationForRequest_completionHandler(&request, &RcBlock::new(take));
        // Whoever asked waits a moment less, and says in the log how it went.
        let image = made.recv_timeout(WAIT + Duration::from_secs(1));
        image.map_err(|_| {
            maker.cancelRequest(&request);
            Late::Slow
        })
    }
}

/// What is in `image`, on white where it is a page.
fn pixels(image: &CGImage, sort: Sort) -> Option<ColorImage> {
    let (wide, high) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    let most = 2 * longest(sort) as usize;
    if !(1..=most).contains(&wide) || !(1..=most).contains(&high) {
        return None;
    }
    // SAFETY: the name is never null.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    let mut bytes = vec![0u8; wide * high * 4];
    let info = CGImageAlphaInfo::PremultipliedLast.0 | CGImageByteOrderInfo::Order32Big.0;
    // SAFETY: there is room for `high` lines of `wide` pixels of four bytes,
    // which stay until what draws in them is gone.
    let canvas = unsafe {
        let to = bytes.as_mut_ptr().cast();
        CGBitmapContextCreate(to, wide, high, 8, wide * 4, Some(&space), info)
    }?;
    let all = CGRect::new(
        CGPoint::new(0.0, 0.0),
        CGSize::new(wide as f64, high as f64),
    );
    if sort == Sort::Document {
        CGContext::set_rgb_fill_color(Some(&canvas), 1.0, 1.0, 1.0, 1.0);
        CGContext::fill_rect(Some(&canvas), all);
    }
    CGContext::draw_image(Some(&canvas), all, Some(image));
    drop(canvas);
    let color = |&[r, g, b, a]: &[u8; 4]| Color32::from_rgba_premultiplied(r, g, b, a);
    let pixels = bytes.as_chunks().0.iter().map(color).collect();
    Some(ColorImage::new([wide, high], pixels))
}
