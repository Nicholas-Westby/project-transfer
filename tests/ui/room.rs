//! Room is the same everywhere: a field is as high as a button, a sentence
//! has its lines together, and a list has room between its rows but none
//! under the last one.

use super::chains::click;
use super::compact::{H, window};
use super::small_windows::shown;
use crate::ui_support::compact::compact;
use crate::ui_support::{open_computers, sample_preview};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::core::TransferState;

/// Fails unless `field` is as high as `button`. `in_line`: beside it too.
fn as_high(h: &H, field: &str, button: &str, in_line: bool) {
    let f = h.get_by_role_and_label(Role::TextInput, field).rect();
    let b = h.get_by_role_and_label(Role::Button, button).rect();
    let same = (f.height() - b.height()).abs() < 0.6;
    let level = !in_line || (f.center().y - b.center().y).abs() < 0.6;
    assert!(same && level, "{field} at {f:?}, {button} at {b:?}");
}

#[test]
fn a_field_of_one_line_is_as_high_as_a_button() {
    let (_, mut h) = window(|_| ());
    as_high(&h, "Search commands", "Add command", false);
    click(&mut h, "Organize");
    as_high(&h, "New group name", "Add group", true);
    click(&mut h, "Cancel");
    open_computers(&mut h);
    as_high(&h, "Address of the other computer", "Add computer", true);
}

/// Words in several looks are one text, and read as one.
#[test]
fn a_sentence_in_several_looks_has_lines_as_close_as_any_text() {
    let (_, h) = window(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    let line = h.get_by_label("Left out.").rect().height();
    let why = h.get_by_label_contains("would empty the copy on").rect();
    let lines = why.height() / line;
    assert!(
        (lines - 2.0).abs() < 0.1,
        "{why:?} is {lines} lines of {line}"
    );
}

/// The room between the second group's heading and what is over it.
fn over_second_group(h: &H) -> f32 {
    let next = h.get_by_label("2 · Bot commands").rect();
    let over = shown(h)
        .into_iter()
        .map(|(r, _)| r)
        .filter(|r| r.left() >= next.left() && r.bottom() <= next.top())
        .map(|r| r.bottom())
        .fold(f32::MIN, f32::max);
    next.top() - over
}

/// A group's box has a margin of its own: room under its last row would
/// leave a blank strip in it.
#[test]
fn a_group_ends_as_close_to_an_open_row_as_to_a_folded_one() {
    let (_, mut h) = window(compact);
    let folded = over_second_group(&h);
    click(&mut h, "API token · Desktop Swift Heron");
    let open = over_second_group(&h);
    assert!(
        open < folded + 0.6,
        "{open} under an open row, else {folded}"
    );
}
