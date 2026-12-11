//! Rendered frames compared pixel by pixel, for what only the screen tells.

use egui::Rect;
use egui_kittest::Harness;
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;
use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard};

/// Taken by a test before it sets up a renderer or draws a frame. On
/// Windows the harness renders through WARP, Microsoft's software
/// renderer, which crashes when several tests set it up and draw at once.
static RENDERING: Mutex<()> = Mutex::new(());

thread_local! {
    static HELD: RefCell<Option<MutexGuard<'static, ()>>> = const { RefCell::new(None) };
}

/// Waits until no other test renders, then keeps the rest waiting until
/// this test's thread ends: the harness also sends textures to its
/// renderer at every step, and drops it last.
pub fn one_at_a_time() {
    HELD.with(|held| {
        let mut held = held.borrow_mut();
        if held.is_none() {
            *held = Some(RENDERING.lock().unwrap_or_else(|e| e.into_inner()));
        }
    });
}

/// Every theme a test of what is drawn has to hold for.
pub const THEMES: [(&str, ThemeChoice); 2] =
    [("dark", ThemeChoice::Dark), ("light", ThemeChoice::Light)];

/// What sets a mark apart from what it is drawn on (WCAG 1.4.11).
pub const MARK: f64 = 3.0;

pub struct Pix {
    w: u32,
    h: u32,
    data: Vec<u8>,
}

pub fn grab(h: &mut Harness<'static, App>) -> Pix {
    one_at_a_time();
    let img = h.render().expect("render");
    Pix {
        w: img.width(),
        h: img.height(),
        data: img.into_raw(),
    }
}

impl Pix {
    fn at(&self, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * self.w + x) * 4) as usize;
        [self.data[i], self.data[i + 1], self.data[i + 2]]
    }

    /// The pixels of `rect`, given in points, grown by `grow` points.
    fn span(&self, rect: Rect, grow: f32, ppp: f32) -> (u32, u32, u32, u32) {
        let r = rect.expand(grow);
        let px = |v: f32, most: u32| ((v * ppp).max(0.0) as u32).min(most);
        (
            px(r.left(), self.w),
            px(r.top(), self.h),
            px(r.right(), self.w),
            px(r.bottom(), self.h),
        )
    }

    /// The colour most of `rect` has: what it is drawn on.
    pub fn commonest(&self, rect: Rect, ppp: f32) -> [u8; 3] {
        let (x0, y0, x1, y1) = self.span(rect, 0.0, ppp);
        let mut counts = std::collections::HashMap::new();
        for y in y0..y1 {
            for x in x0..x1 {
                *counts.entry(self.at(x, y)).or_insert(0u32) += 1;
            }
        }
        let most = counts.into_iter().max_by_key(|(_, n)| *n);
        most.map(|(c, _)| c).expect("a rect on the frame")
    }

    /// How many pixels of `rect` stand out from `from` by `MARK` or more.
    pub fn standing_out(&self, rect: Rect, ppp: f32, from: [u8; 3]) -> usize {
        let (x0, y0, x1, y1) = self.span(rect, 0.0, ppp);
        let mut n = 0;
        for y in y0..y1 {
            for x in x0..x1 {
                n += usize::from(ratio(self.at(x, y), from) >= MARK);
            }
        }
        n
    }
}

fn luminance(c: [u8; 3]) -> f64 {
    let f = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

/// The contrast between two colours, as WCAG counts it: 1 to 21.
pub fn ratio(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// How many pixels in and just around `rect` turned, from `before` to
/// `after`, into a colour that stands out by `MARK` from the one they had.
pub fn marked(before: &Pix, after: &Pix, rect: Rect, ppp: f32) -> usize {
    marked_at(before, after, rect, rect, ppp)
}

/// `marked` for something at `was` before and at `now`, as large, after:
/// what had moved, as a scroll moves it.
#[allow(dead_code)] // Not every test binary uses it.
pub fn marked_at(before: &Pix, after: &Pix, was: Rect, now: Rect, ppp: f32) -> usize {
    let (x0, y0, x1, y1) = before.span(was, 8.0, ppp);
    let (dx, dy) = (
        (now.left() - was.left()) * ppp,
        (now.top() - was.top()) * ppp,
    );
    let (dx, dy) = (dx.round() as i64, dy.round() as i64);
    let mut n = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            let (ax, ay) = (i64::from(x) + dx, i64::from(y) + dy);
            if ax < 0 || ay < 0 || ax >= i64::from(after.w) || ay >= i64::from(after.h) {
                continue;
            }
            let later = after.at(ax as u32, ay as u32);
            n += usize::from(ratio(before.at(x, y), later) >= MARK);
        }
    }
    n
}
