//! Rendered frames compared pixel by pixel, for what only the screen tells.

use super::FakeBackend;
use egui::{Rect, ThemePreference};
use egui_kittest::Harness;
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;
use project_transfer::ui::theme::preference;
use std::cell::RefCell;
use std::sync::{LazyLock, Mutex, MutexGuard};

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

/// Every theme a test of what is drawn has to hold for, tagged by its
/// name, from the one list of themes: Match system shows Dark or Light.
static TAGGED: LazyLock<Vec<(String, ThemeChoice)>> = LazyLock::new(|| {
    let tag = |t: ThemeChoice| t.name().to_lowercase().replace(' ', "-");
    ThemeChoice::ALL
        .into_iter()
        .filter(|t| *t != ThemeChoice::System)
        .map(|t| (tag(t), t))
        .collect()
});

/// `TAGGED`, Dark first.
pub fn themes() -> impl Iterator<Item = (&'static str, ThemeChoice)> {
    TAGGED.iter().map(|(tag, t)| (tag.as_str(), *t))
}

/// Shows the window `h` over `fake` to `check` in each look in turn, as
/// its user does from Settings: one window, as setting one up costs more
/// than most checks. The dark looks first, then the light ones: egui lays
/// all text out again when a look's own theme turns from one to the other.
#[allow(dead_code)] // Not every test binary uses it.
pub fn each_look(
    fake: &FakeBackend,
    h: &mut Harness<'static, App>,
    mut check: impl FnMut(&str, ThemeChoice, &mut Harness<'static, App>),
) {
    let mut looks: Vec<_> = themes().collect();
    looks.sort_by_key(|(_, t)| preference(*t) != ThemePreference::Dark);
    for (tag, theme) in looks {
        fake.update(|s| s.me.theme = theme);
        h.run_ok();
        check(tag, theme, h);
    }
}

/// What sets a mark apart from what it is drawn on (WCAG 1.4.11).
pub const MARK: f64 = 3.0;

/// A picture of a window, or of the part of it that starts `at`, in
/// pixels from its top left.
pub struct Pix {
    at: [u32; 2],
    w: u32,
    h: u32,
    data: Vec<u8>,
}

pub fn grab(h: &mut Harness<'static, App>) -> Pix {
    one_at_a_time();
    let img = h.render().expect("render");
    Pix::new([0, 0], [img.width(), img.height()], img.into_raw())
}

impl Pix {
    /// RGBA rows `size[0]` wide.
    pub fn new(at: [u32; 2], size: [u32; 2], data: Vec<u8>) -> Pix {
        let [w, h] = size;
        assert_eq!(data.len(), (w * h * 4) as usize, "a whole picture");
        Pix { at, w, h, data }
    }

    /// The colour of the window's pixel `x`, `y`, which the picture holds.
    fn at(&self, x: u32, y: u32) -> [u8; 3] {
        let i = (((y - self.at[1]) * self.w + (x - self.at[0])) * 4) as usize;
        [self.data[i], self.data[i + 1], self.data[i + 2]]
    }

    fn holds(&self, x: i64, y: i64) -> bool {
        let [left, top] = self.at.map(i64::from);
        (left..left + i64::from(self.w)).contains(&x) && (top..top + i64::from(self.h)).contains(&y)
    }

    /// The pixels of `rect`, given in points, grown by `grow` points, as
    /// far as the picture goes.
    fn span(&self, rect: Rect, grow: f32, ppp: f32) -> (u32, u32, u32, u32) {
        let r = rect.expand(grow);
        let px = |v: f32, least: u32, most: u32| ((v * ppp).max(0.0) as u32).clamp(least, most);
        let [left, top] = self.at;
        (
            px(r.left(), left, left + self.w),
            px(r.top(), top, top + self.h),
            px(r.right(), left, left + self.w),
            px(r.bottom(), top, top + self.h),
        )
    }

    /// How many pixels nothing was painted on: the desktop, or the frame
    /// before, shows there.
    #[allow(dead_code)] // Not every test binary uses it.
    pub fn unpainted(&self) -> usize {
        let all = self.data.as_chunks::<4>().0;
        all.iter().filter(|p| p[3] != 255).count()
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

/// Each channel value's light, worked out once: a check compares tens of
/// thousands of pixels.
static LINEAR: LazyLock<[f64; 256]> = LazyLock::new(|| {
    std::array::from_fn(|v| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    })
});

/// Whether every pixel of `part` is the same, alpha too, as that pixel
/// in `whole`; else how many differ and the first that does.
#[allow(dead_code)] // Not every test binary uses it.
pub fn same(whole: &Pix, part: &Pix) -> Result<(), String> {
    let mut differ = Vec::new();
    for y in part.at[1]..part.at[1] + part.h {
        for x in part.at[0]..part.at[0] + part.w {
            let rgba = |p: &Pix| {
                let i = (((y - p.at[1]) * p.w + (x - p.at[0])) * 4) as usize;
                [p.data[i], p.data[i + 1], p.data[i + 2], p.data[i + 3]]
            };
            if !whole.holds(i64::from(x), i64::from(y)) {
                differ.push((x, y, 255));
                continue;
            }
            let (a, b) = (rgba(whole), rgba(part));
            let most = (0..4).map(|k| a[k].abs_diff(b[k])).max().unwrap_or(0);
            if most > 0 {
                differ.push((x, y, most));
            }
        }
    }
    match differ.first() {
        None => Ok(()),
        Some(first) => {
            let most = differ.iter().map(|d| d.2).max().unwrap_or(0);
            let n = differ.len();
            Err(format!(
                "{n} pixels differ, by {most} at most, first at {first:?}"
            ))
        }
    }
}

fn luminance(c: [u8; 3]) -> f64 {
    let f = |v: u8| LINEAR[usize::from(v)];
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
            if !after.holds(ax, ay) {
                continue;
            }
            let later = after.at(ax as u32, ay as u32);
            n += usize::from(ratio(before.at(x, y), later) >= MARK);
        }
    }
    n
}
