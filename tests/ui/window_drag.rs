//! Moving the window by its header on Linux, where a drag has to start on
//! the press: only the header's unused space starts one.
#![cfg(target_os = "linux")]

use crate::ui_support::{FakeBackend, ui_harness};
use egui_kittest::kittest::Queryable;

#[test]
fn linux_starts_moving_on_press_only_in_unused_header_space() {
    use egui::{Event, Modifiers, PointerButton, ViewportCommand};
    for (target, should_move) in [
        ("Project Transfer", true),
        ("Settings", false),
        ("Close window", false),
    ] {
        let mut h = ui_harness(FakeBackend::seeded());
        let pos = h.get_by_label(target).rect().center();
        h.hover_at(pos);
        h.run_ok();
        h.input_mut().events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        });
        h.step();
        let moved = h
            .output()
            .viewport_output
            .values()
            .flat_map(|v| &v.commands)
            .any(|cmd| matches!(cmd, ViewportCommand::StartDrag));
        assert_eq!(moved, should_move, "{target}");
    }
}
