//! Room is the same everywhere: a sentence has its lines together.

use super::compact::window;
use crate::ui_support::sample_preview;
use egui_kittest::kittest::Queryable;
use project_transfer::core::TransferState;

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
