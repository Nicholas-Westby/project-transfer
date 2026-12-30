//! The pixels of a picture that Windows hands out.

use egui::{Color32, ColorImage};
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::{
    BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, GetObjectW, HBITMAP, HDC,
};

/// One that was handed to this app to keep, and is in no device.
pub(super) struct Bitmap(pub(super) HBITMAP);

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: nothing else has it.
        unsafe { DeleteObject(self.0) };
    }
}

struct Device(HDC);

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: made by `pixels`, and given back once.
        unsafe { DeleteDC(self.0) };
    }
}

/// What is in `bitmap`, whose colours have their `alpha` in them or are all
/// of it. No side of it is longer than `most`.
pub(super) fn pixels(bitmap: &Bitmap, alpha: bool, most: i32) -> Option<ColorImage> {
    let mut found = BITMAP::default();
    let long = size_of::<BITMAP>() as i32;
    // SAFETY: writes at most `long` bytes to what has as many.
    let read = unsafe { GetObjectW(bitmap.0, long, (&raw mut found).cast()) };
    let (wide, high) = (found.bmWidth, found.bmHeight.abs());
    if read != long || !(1..=most).contains(&wide) || !(1..=most).contains(&high) {
        return None;
    }
    // Asked for from the top down, whichever way it is kept.
    let header = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: wide,
        biHeight: -high,
        biPlanes: 1,
        biBitCount: 32,
        ..Default::default()
    };
    let mut asked = BITMAPINFO {
        bmiHeader: header,
        ..Default::default()
    };
    let mut bytes = vec![[0u8; 4]; wide as usize * high as usize];
    // SAFETY: a device of this thread's own, for the call below.
    let device = Device(unsafe { CreateCompatibleDC(null_mut()) });
    if device.0.is_null() {
        return None;
    }
    // SAFETY: there is room for `high` lines of `wide` pixels of four bytes.
    let lines = unsafe {
        let to = bytes.as_mut_ptr().cast();
        GetDIBits(
            device.0,
            bitmap.0,
            0,
            high as u32,
            to,
            &mut asked,
            DIB_RGB_COLORS,
        )
    };
    if lines != high {
        return None;
    }
    let color = |[b, g, r, a]: [u8; 4]| match alpha {
        // No colour is stronger than its alpha, or it would glow.
        true => Color32::from_rgba_premultiplied(r.min(a), g.min(a), b.min(a), a),
        false => Color32::from_rgb(r, g, b),
    };
    let pixels = bytes.into_iter().map(color).collect();
    Some(ColorImage::new([wide as usize, high as usize], pixels))
}
