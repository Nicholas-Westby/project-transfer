//! Which files of a sheet show in place, and what comes into view with
//! them.

use super::Known;
use crate::run_files::{Look, Preview};
use egui::Ui;
use std::collections::BTreeSet;

/// How many lines a text has at most that shows without being asked for.
pub(super) const SHORT: usize = 12;

/// Which files of a sheet show in place, by their numbers in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui) struct Opened {
    pub(super) files: BTreeSet<usize>,
    /// Those of a long text that show all of it, and not only its start.
    pub(super) whole: BTreeSet<usize>,
    /// Whether one that is alone and short was opened, or won't be.
    settled: bool,
    /// The one that was opened last, while it is still read.
    awaited: Option<usize>,
}

impl Opened {
    /// File `n` was taken off the list, and those after it moved up.
    pub fn removed(&mut self, n: usize) {
        for of in [&mut self.files, &mut self.whole] {
            let others = std::mem::take(of).into_iter().filter(|&i| i != n);
            *of = others.map(|i| if i > n { i - 1 } else { i }).collect();
        }
        self.awaited = None;
    }

    /// Shows file `n` in place, from its start, or hides it.
    pub(super) fn turn(&mut self, n: usize, on: bool) {
        self.whole.remove(&n);
        match on {
            true => _ = self.files.insert(n),
            false => _ = self.files.remove(&n),
        }
    }

    /// Whether what shows of file `n` is to be brought into view: as it
    /// `opens`, and once more when there is something of it, if it was still
    /// `read` then. By that time its user may have gone on.
    pub(super) fn comes(&mut self, ui: &Ui, n: usize, opens: bool, read: bool) -> bool {
        let moved = ui
            .input(|i| i.pointer.any_pressed() || i.is_scrolling() || i.events.iter().any(is_key));
        let awaited = self.awaited == Some(n);
        if opens {
            self.awaited = read.then_some(n);
        } else if awaited && (moved || !read) {
            self.awaited = None;
        }
        opens || awaited && !read && !moved
    }

    /// Opens a short text that is the one file of a sheet as soon as it is
    /// read, once: it is less to read than the click would take.
    pub fn alone(&mut self, known: &Known) {
        let Known::Here(preview) = known else {
            return;
        };
        if !std::mem::replace(&mut self.settled, true) && is_short(preview) {
            self.files.insert(0);
        }
    }
}

fn is_short(preview: &Preview) -> bool {
    let Look::Text(e) = &preview.look else {
        return false;
    };
    !e.cut && !e.text.trim().is_empty() && e.lines.is_some_and(|n| n <= SHORT) && e.text.len() < 800
}

fn is_key(event: &egui::Event) -> bool {
    matches!(event, egui::Event::Key { pressed: true, .. })
}
