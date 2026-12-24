//! Where the keyboard goes once it deleted a command: to the row that takes
//! its place, or else to the last one. The button it was on goes with the
//! row, and the next Tab would start at the top of the window.

use crate::model::groups::Row;
use egui::{Key, Ui};

/// For how many seconds the row may take to go.
const SOON: f64 = 2.0;

pub(super) struct Deleted {
    row: Row,
    /// Its place in the list, as last drawn.
    at: usize,
    since: f64,
}

impl Deleted {
    /// A click leaves the keyboard alone.
    pub fn by_key(ui: &Ui, row: Row) -> Option<Deleted> {
        let (clicked, since) = ui.input(|i| (i.pointer.any_click(), i.time));
        (!clicked).then_some(Deleted { row, at: 0, since })
    }
}

/// Which of `rows`, all in the list from the top down, gets the keyboard
/// in this pass.
pub(super) fn next(deleted: &mut Option<Deleted>, ui: &Ui, rows: &[Row]) -> Option<Row> {
    let d = deleted.as_mut()?;
    if let Some(at) = rows.iter().position(|r| *r == d.row) {
        d.at = at;
        if ui.input(|i| i.time) - d.since > SOON {
            *deleted = None;
        }
        return None;
    }
    // A key held down would go on to press what it leads to.
    if ui.input(|i| i.key_down(Key::Enter) || i.key_down(Key::Space)) {
        return None;
    }
    let next = rows.get(d.at).or(rows.last()).copied();
    *deleted = None;
    next
}
