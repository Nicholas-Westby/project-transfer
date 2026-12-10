//! Ignoring a preview's line by keyboard: once the new preview comes
//! without the line, the keyboard is back on the list, at the line now in
//! that place.

mod ui_support;

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::core::TransferState;
use project_transfer::manifest::Change;
use ui_support::a11y::focused_name;
use ui_support::preview::{button, press, preview};

#[test]
fn ignoring_a_line_by_keyboard_keeps_the_keyboard_in_the_list() {
    let (fake, mut h) = preview(|_| {});
    button(&h, "Ignore todo.txt in app…").focus();
    h.run();
    press(&mut h, Key::Enter);
    h.get_by_role_and_label(Role::Button, "Add to ignore list")
        .focus();
    h.run();
    press(&mut h, Key::Enter);
    assert_eq!(focused_name(&h), "Ignore todo.txt in app…");
    // What the core does with AddIgnore: a new preview without the line.
    fake.update(|s| {
        if let TransferState::Ready(p) = &mut s.transfer {
            for f in &mut p.folders {
                f.plan
                    .changes
                    .retain(|c| !matches!(c, Change::RemoveFile(r) if r == "todo.txt"));
            }
        }
    });
    h.run();
    h.run();
    // A screen reader hears the list's current line: the one that came
    // after todo.txt, now in its place.
    let now = focused_name(&h);
    assert!(now.contains("old-sketches"), "the keyboard is on {now:?}");
    // Tab goes on to the Ignore… of the line now in that place.
    press(&mut h, Key::Tab);
    let next = focused_name(&h);
    assert!(
        next.starts_with("Ignore ") && next != "Ignore todo.txt in app…",
        "{next}"
    );
}
