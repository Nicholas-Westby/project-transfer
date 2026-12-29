//! The files before and after the one the viewer shows, in the list it was
//! opened from: a person who reads through what changed goes from one to
//! the next without closing it.

use super::theme::Palette;
use super::tips::Tips as _;
use super::{focus, held, said, sheets, widgets};
use crate::viewer::{FileAsk, FileView};
use egui::{Align2, Button, Context, Sense, TextStyle, Ui, vec2};
use std::cmp::Ordering;

/// The buttons have their words where that leaves the title this much room.
const TITLE: f32 = 400.0;

/// How long the file before stays in sight while the next one is read, in
/// seconds. Most are read in less, and the sheet would only flicker.
const STILL: f64 = 0.2;

/// What is beside the file that shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Steps {
    /// Which file of its list it is, from 1, and of how many. None once it is
    /// off the list.
    at: Option<(usize, usize)>,
    before: Option<FileAsk>,
    after: Option<FileAsk>,
}

impl Steps {
    /// Of the files `all`, in order. `order` says where one is beside the
    /// file that shows, and `ask` what opens it.
    pub(super) fn among<T>(
        all: &[T],
        order: impl Fn(&T) -> Ordering,
        ask: impl Fn(&T) -> Option<FileAsk>,
    ) -> Steps {
        let at = all.iter().position(|l| order(l) == Ordering::Equal);
        let (before, after) = match at {
            Some(n) => (n, n + 1),
            // Beside the place it had.
            None => {
                let n = all.iter().take_while(|l| order(l) == Ordering::Less);
                let n = n.count();
                (n, n)
            }
        };
        let one = |n: Option<usize>| n.and_then(|n| all.get(n)).and_then(&ask);
        Steps {
            at: at.map(|n| (n + 1, all.len())),
            before: one(before.checked_sub(1)),
            after: one(Some(after)),
        }
    }

    /// Whether there is any file to go to.
    pub(super) fn any(&self) -> bool {
        self.before.is_some() || self.after.is_some()
    }

    /// Which file of its list this is, and the buttons that go to the ones
    /// beside it. Returns the one asked for.
    pub(super) fn show(&self, ui: &mut Ui, words: bool) -> Option<&FileAsk> {
        if let Some((n, all)) = self.at {
            // The same room for each of them: the sheet, which is centred,
            // would move by what one is wider than the one before.
            let size = vec2(widest(ui, all), ui.text_style_height(&TextStyle::Body));
            let (rect, r) = ui.allocate_exact_size(size, Sense::hover());
            let (font, muted) = (
                TextStyle::Body.resolve(ui.style()),
                Palette::of(ui.ctx()).muted(),
            );
            let (at, text) = (rect.right_center(), format!("{n} of {all}"));
            ui.painter()
                .text(at, Align2::RIGHT_CENTER, text, font, muted);
            said::label(&r, &format!("File {n} of {all}"));
            said::polite(ui, &r);
        }
        // What the file was opened for comes after them.
        sheets::starts_past(ui, |ui| {
            let mut go = None;
            for (name, sign, to) in [
                ("Previous file", "‹", &self.before),
                ("Next file", "›", &self.after),
            ] {
                let button = match words {
                    true => Button::new(name),
                    false => Button::new(sign).min_size(vec2(28.0, 24.0)),
                };
                let r = focus::keep(ui, name, |ui| held::button(ui, to.is_some(), button));
                let r = match words {
                    true => r,
                    false => said::named(r.tip(name), name),
                };
                if r.clicked() {
                    go = to.as_ref();
                }
            }
            go
        })
    }
}

/// How wide the widest count is of `all` files. Digits differ in width.
fn widest(ui: &Ui, all: usize) -> f32 {
    let long = all.to_string().len();
    let digits = (0..10).map(|d| widgets::text_width(ui, d.to_string().repeat(long)));
    digits.fold(0.0, f32::max) + widgets::text_width(ui, format!(" of {all}"))
}

/// Whether the buttons have their words beside a title in the sheet `ui`.
pub(super) fn has_words(ui: &Ui) -> bool {
    let words = ["Previous file", "Next file", "999 of 999"];
    let text: f32 = words.map(|w| widgets::text_width(ui, w)).iter().sum();
    let around = 4.0 * ui.spacing().button_padding.x + 3.0 * ui.spacing().item_spacing.x;
    ui.available_width() - text - around >= TITLE
}

/// The file the viewer showed last.
#[derive(Clone, Debug, Default)]
pub struct Viewed {
    whole: Option<FileView>,
    /// The opening that is read now, and since when.
    next: Option<(u64, f64)>,
}

impl Viewed {
    /// Takes in what the viewer is to show, if it is open. Returns the file
    /// before it, if that one stays in sight for now.
    pub(super) fn follow(&mut self, ctx: &Context, now: Option<&FileView>) -> Option<FileView> {
        let Some(now) = now else {
            *self = Viewed::default();
            return None;
        };
        if now.shown.as_ref().is_some_and(|s| !s.waiting) {
            (self.whole, self.next) = (Some(now.clone()), None);
            return None;
        }
        let whole = self.whole.clone().filter(|w| w.opened != now.opened)?;
        let time = ctx.input(|i| i.time);
        let since = match self.next {
            Some((opened, since)) if opened == now.opened => since,
            _ => time,
        };
        self.next = Some((now.opened, since));
        let left = since + STILL - time;
        if left <= 0.0 {
            return None;
        }
        ctx.request_repaint_after_secs(left as f32);
        Some(whole)
    }
}

#[cfg(test)]
#[path = "file_steps_tests.rs"]
mod tests;
