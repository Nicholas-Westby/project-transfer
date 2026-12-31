//! The bar under the one at the top that says, wherever its user is in the
//! app, which projects go to another computer or come from one as they
//! change: one that is overlooked would go on all day. Each has a line with
//! the way to its project and Stop, the ones that another computer started
//! too. The window's title says it as well, for the taskbar.

use super::continuous_line::{self as line, cut, mark};
use super::continuous_words as words;
use super::second_click::FirstClick;
use super::theme::Palette;
use super::{App, Sheet, focus, links, rows, said, widgets};
use crate::core::UiState;
use egui::{Frame, Id, Margin, Panel, Rect, Response, Ui, ViewportCommand};
use uuid::Uuid;

/// How many have a line at most, how much of the window's height their
/// lines take at most, and how tall one is. The last line is for the rest.
const LINES: usize = 4;
const SHARE: f32 = 0.2;
const TALL: f32 = 33.0;

/// Whose lines stood below each other and how tall they were, and where the
/// pointer was as that changed. The next one's Stop can be where one just
/// was, and the second click of a double click would end that one too.
#[derive(Default)]
pub(super) struct Lines {
    shown: Vec<(Uuid, i32)>,
    moved: Option<FirstClick>,
}

impl Lines {
    pub(super) fn show(&mut self, ui: &Ui, now: Vec<(Uuid, i32)>) {
        if self.shown != now {
            self.shown = now;
            self.moved = FirstClick::at_pointer(ui);
        }
    }

    /// Once they and all that they moved are drawn, in `rect`: a click that
    /// was on its way there does nothing.
    pub(super) fn settle(&mut self, ui: &Ui, id: Id, rect: Rect) {
        if self.moved.is_some_and(|c| c.cover(ui, id, rect)) {
            self.moved = None;
        }
    }
}

/// What is kept of the bar between frames.
#[derive(Default)]
pub(super) struct Bar {
    lines: Lines,
    /// Those of the sheet with all of them.
    pub(super) all: Lines,
    /// Something in it had the keyboard.
    keys: bool,
    /// The window's title, once it isn't the app's name alone.
    title: Option<String>,
}

impl App {
    /// The bar, while anything is on.
    pub(super) fn continuous_bar(&mut self, ui: &mut Ui, s: &UiState) {
        self.continuous_title(ui, s);
        let own = lines(ui.ctx().content_rect().height(), s.continuous.len());
        // One line of text each, whatever it says.
        let shown = s.continuous[..own].iter().map(|on| (on.id, 0));
        self.view.continuous.lines.show(ui, shown.collect());
        let keys = match s.continuous.is_empty() {
            true => {
                // What comes next keeps its ids, and with them the keyboard.
                ui.skip_ahead_auto_ids(1);
                false
            }
            false => {
                let fill = Palette::of(ui.ctx()).row.fill;
                let margin = Margin::symmetric(16, 3);
                let bar = Panel::top("continuous")
                    .frame(Frame::new().fill(fill).inner_margin(margin))
                    .resizable(false)
                    .show_separator_line(false);
                let shown = bar.show(ui, |ui| {
                    let lines = |ui: &mut Ui| self.continuous_lines(ui, s, own);
                    let (first, lost) = focus::watch(ui, "lines", lines);
                    // It was on the Stop of one that is off now. Never the
                    // next Stop, which a key that is held would press.
                    if lost {
                        first.request_focus();
                    }
                    lost || focus::inside(ui)
                });
                shown.inner
            }
        };
        // Gone with the last one, it leaves the keyboard to the list.
        if std::mem::replace(&mut self.view.continuous.keys, keys) && s.continuous.is_empty() {
            self.view.row_focus = self.view.selected;
            self.view.home_focus = self.view.selected.is_none();
        }
    }

    /// Once the bar and all that it moved are drawn, in `rect`.
    pub(super) fn continuous_settles(&mut self, ui: &Ui, rect: Rect) {
        let id = Id::unique("what the continuous bar moved");
        self.view.continuous.lines.settle(ui, id, rect);
    }

    fn continuous_title(&mut self, ui: &Ui, s: &UiState) {
        let title = words::title(s);
        let last = &mut self.view.continuous.title;
        let known = match last {
            Some(last) => *last == title,
            None => s.continuous.is_empty(),
        };
        if !known {
            ui.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            *last = Some(title);
        }
    }

    /// The lines of the first `own`, and one for the rest. Returns the first
    /// control in them.
    fn continuous_lines(&mut self, ui: &mut Ui, s: &UiState, own: usize) -> Response {
        let mut first = None;
        for on in &s.continuous[..own] {
            let open = focus::keep(ui, on.id, |ui| {
                let two = line::two_rows(ui, s, on);
                let row = rows::Ends::new(ui, ("continuous", on.id)).spacing(links::gap(ui));
                let row = match two {
                    true => row.height(line::two_tall(ui)),
                    false => row,
                };
                let words = |ui: &mut Ui| line::words(ui, s, on, two);
                let links = |ui: &mut Ui| self.continuous_links(ui, s, on);
                row.truncate().show(ui, words, links).1
            });
            first.get_or_insert(open);
        }
        if own < s.continuous.len() {
            let show = focus::keep(ui, "the rest", |ui| self.continuous_rest(ui, s, own));
            first.get_or_insert(show);
        }
        first.expect("something is on")
    }

    /// The line for all but the first `shown`.
    fn continuous_rest(&mut self, ui: &mut Ui, s: &UiState, shown: usize) -> Response {
        let pal = Palette::of(ui.ctx());
        let (rest, trouble) = words::rest(s, shown);
        let row = rows::Ends::new(ui, "the rest").spacing(links::gap(ui));
        let left = |ui: &mut Ui| {
            mark(ui, trouble.is_some(), shown == 0);
            let look = trouble.as_deref().unwrap_or_default();
            cut(ui, &[(&rest, pal.ink), (look, pal.changed)]);
        };
        let right = |ui: &mut Ui| {
            let r = widgets::quiet(ui, "Show all", Some(pal.route));
            said::named(r, "Show all continuous transfers")
        };
        let r = row.truncate().show(ui, left, right).1;
        if r.clicked() {
            self.view.sheet = Sheet::AllContinuous;
        }
        r
    }
}

/// How many of `all` have a line of their own in a window so tall.
fn lines(window: f32, all: usize) -> usize {
    let fit = ((window * SHARE / TALL) as usize).clamp(1, LINES);
    if all <= fit { all } else { fit - 1 }
}

#[cfg(test)]
mod tests {
    use super::lines;

    /// At most a fifth of the window, with a line for the rest among them.
    #[test]
    fn a_low_window_keeps_its_room_for_the_page() {
        let of = |window, all| lines(window, all);
        assert_eq!([1, 2, 4, 5, 9].map(|n| of(720.0, n)), [1, 2, 4, 3, 3]);
        assert_eq!([1, 2, 3, 4].map(|n| of(600.0, n)), [1, 2, 3, 2]);
        assert_eq!([1, 2, 3].map(|n| of(480.0, n)), [1, 2, 1]);
        // Two are one line that counts them, in the lowest.
        assert_eq!([1, 2, 3].map(|n| of(300.0, n)), [1, 0, 0]);
    }
}
