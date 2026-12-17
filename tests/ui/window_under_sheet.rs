//! While a sheet is open the bar goes on doing a title bar's work for its
//! window: moving it, filling the screen with it, and the buttons at its
//! end. None of that closes the sheet, and the rest of the bar still
//! answers nothing.

use crate::ui_support::a11y::dialogs;
use crate::ui_support::{FakeBackend, ui_harness};
use egui::{Event, Modifiers, PointerButton, Pos2, ViewportCommand, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::ui::App;

type H = Harness<'static, App>;

fn with_sheet() -> H {
    let mut h = ui_harness(FakeBackend::seeded());
    h.get_by_label("Settings").click();
    h.run_ok();
    assert_eq!(dialogs(&h).len(), 1);
    h
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// What the window was asked to do over the next `frames`.
fn asked(h: &mut H, frames: usize) -> Vec<ViewportCommand> {
    let mut all = Vec::new();
    for _ in 0..frames {
        h.step();
        let out = h.output();
        all.extend(
            out.viewport_output
                .values()
                .flat_map(|v| v.commands.clone()),
        );
    }
    all
}

#[test]
fn dragging_the_bar_moves_the_window_and_keeps_the_sheet() {
    let mut h = with_sheet();
    let from = h.get_by_label("Project Transfer").rect().center();
    let to = from + vec2(60.0, 30.0);
    // A frame for each: Linux starts the move on the press, the others once
    // the pointer has gone far enough.
    h.hover_at(from);
    let mut asked_for = asked(&mut h, 1);
    h.event(button(from, true));
    asked_for.extend(asked(&mut h, 1));
    h.hover_at(to);
    asked_for.extend(asked(&mut h, 2));
    assert!(
        asked_for.contains(&ViewportCommand::StartDrag),
        "{asked_for:?}"
    );
    h.event(button(to, false));
    h.run_ok();
    assert_eq!(dialogs(&h).len(), 1);
}

#[test]
fn a_double_click_on_the_bar_fills_the_screen_and_keeps_the_sheet() {
    let mut h = with_sheet();
    let pos = h.get_by_label("Project Transfer").rect().center();
    // In one frame: the harness gives each queued event a frame of its
    // own, a quarter second apart, too slow for a double-click.
    for pressed in [true, false, true, false] {
        h.input_mut().events.push(button(pos, pressed));
    }
    let asked_for = asked(&mut h, 2);
    assert!(
        asked_for.contains(&ViewportCommand::Maximized(true)),
        "{asked_for:?}"
    );
    h.run_ok();
    assert_eq!(dialogs(&h).len(), 1);
}

/// macOS draws the window's buttons itself, over the app and any sheet.
#[cfg(not(target_os = "macos"))]
#[test]
fn the_buttons_for_the_window_work_and_the_rest_of_the_bar_does_not() {
    for (name, does) in [
        ("Minimize window", Some(ViewportCommand::Minimized(true))),
        ("Maximize window", Some(ViewportCommand::Maximized(true))),
        ("Close window", Some(ViewportCommand::Close)),
        ("Help", None),
    ] {
        let mut h = with_sheet();
        h.get_by_label(name).click();
        let asked_for = asked(&mut h, 4);
        let window = |c: &&ViewportCommand| {
            use ViewportCommand::{Close, Maximized, Minimized};
            matches!(c, Minimized(_) | Maximized(_) | Close)
        };
        let did: Vec<_> = asked_for.iter().filter(window).collect();
        assert_eq!(did, does.iter().collect::<Vec<_>>(), "{name}");
        h.run_ok();
        let open = dialogs(&h);
        assert_eq!(open.len(), 1, "{name}");
        let title = crate::ui_support::a11y::name(&open[0]);
        assert_eq!(title, "Settings", "{name}");
    }
}
