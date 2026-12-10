//! Rendered frames compared pixel by pixel, for what only the screen tells.

use egui::Rect;
use egui_kittest::Harness;
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;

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
    let (x0, y0, x1, y1) = before.span(rect, 8.0, ppp);
    let mut n = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            n += usize::from(ratio(before.at(x, y), after.at(x, y)) >= MARK);
        }
    }
    n
}
