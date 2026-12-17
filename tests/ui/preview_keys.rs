//! A transfer's preview by keyboard: a list is one stop, the arrows move
//! through its lines, Space ticks, Enter opens, and Tab goes on to the
//! current line's "Ignore…".

use crate::ui_support::a11y::{focused_name, takes_focus};
use crate::ui_support::preview::{H, KEYS, button, enter, open, press, preview, tick};
use crate::ui_support::{FakeBackend, changed, ui_harness, with_drawings};
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::viewer::Copies;

const CLICKS: &str = "Untick a line to leave it as it is on Desktop Swift Heron this time. Click \
                      a file to see both copies.";

/// Every stop Tab makes, once round, by name.
fn stops(h: &mut H) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..60 {
        press(h, Key::Tab);
        let at = focused_name(h);
        if seen.first() == Some(&at) {
            break;
        }
        seen.push(at);
    }
    seen
}

#[test]
fn a_list_is_one_stop_and_the_ignore_of_its_current_line_another() {
    let (_, mut h) = preview(|_| {});
    let want = [
        "Explain a path…",
        "Removed (313 files)",
        "todo.txt, in app",
        "Ignore todo.txt in app…",
        "Changed (1 file, 1 unticked)",
        "README.md (newer on Desktop Swift Heron), in app",
        "Ignore README.md in app…",
        "Added (4 files)",
        "Timestamp only (1 file)",
        "Skipped (1 file)",
        "Cancel",
        "Push 319 file changes to Desktop Swift Heron",
        "Ignore files…",
    ];
    assert_eq!(stops(&mut h), want);
}

#[test]
fn more_lines_add_no_stops() {
    let (_, mut a) = preview(|_| {});
    let fake = FakeBackend::seeded();
    fake.update(with_drawings);
    let mut b = ui_harness(fake);
    assert_eq!(stops(&mut a).len(), stops(&mut b).len());
}

#[test]
fn down_then_space_unticks_the_second_line_and_enter_opens_it() {
    let (fake, mut h) = preview(|_| {});
    enter(&mut h, "Changed");
    assert_eq!(
        focused_name(&h),
        "README.md (newer on Desktop Swift Heron), in app"
    );
    press(&mut h, Key::ArrowDown);
    assert_eq!(focused_name(&h), "plants.json, in app");
    press(&mut h, Key::Space);
    press(&mut h, Key::Enter);
    let want = vec![
        tick("plants.json", false),
        open("plants.json", Copies::Both),
    ];
    assert_eq!(fake.actions(), want);
}

#[test]
fn space_ticks_a_line_that_is_unticked() {
    let (fake, mut h) = preview(|_| {});
    enter(&mut h, "Changed");
    press(&mut h, Key::Space);
    assert_eq!(fake.actions(), vec![tick("README.md", true)]);
}

#[test]
fn the_arrows_home_and_end_stay_in_the_list() {
    let (_, mut h) = preview(|_| {});
    let folder = "Remove folder old-sketches (312 files, 280 of them ignored), in app";
    enter(&mut h, "Removed");
    for (key, at) in [
        (Key::ArrowUp, "todo.txt, in app"),
        (Key::End, folder),
        (Key::ArrowDown, folder),
        (Key::Home, "todo.txt, in app"),
        (Key::PageDown, folder),
        (Key::PageUp, "todo.txt, in app"),
    ] {
        press(&mut h, key);
        assert_eq!(focused_name(&h), at, "after {key:?}");
    }
}

#[test]
fn enter_opens_nothing_on_a_folders_line_and_space_still_unticks_it() {
    let (fake, mut h) = preview(|_| {});
    enter(&mut h, "Removed");
    press(&mut h, Key::End);
    press(&mut h, Key::Enter);
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    press(&mut h, Key::Space);
    assert_eq!(fake.actions(), vec![tick("old-sketches", false)]);
}

#[test]
fn space_leaves_a_line_under_an_unticked_folder_as_it_is() {
    let (fake, mut h) = preview(|p| {
        p.folders[0].unticked.insert("src".into());
    });
    h.get_by_label_contains("Added (").click();
    h.run();
    enter(&mut h, "Added");
    assert_eq!(focused_name(&h), "src/new.rs, in app");
    press(&mut h, Key::Space);
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
}

#[test]
fn ignore_is_there_without_the_pointer_and_tab_stops_at_the_current_lines() {
    let (fake, mut h) = preview(|_| {});
    assert!(takes_focus(&button(&h, "Ignore todo.txt in app…")));
    assert!(!takes_focus(&button(&h, "Ignore old-sketches in app…")));
    enter(&mut h, "Removed");
    press(&mut h, Key::ArrowDown);
    assert!(!takes_focus(&button(&h, "Ignore todo.txt in app…")));
    press(&mut h, Key::Tab);
    assert_eq!(focused_name(&h), "Ignore old-sketches in app…");
    press(&mut h, Key::Enter);
    let d = h.state().view.ignore.clone().expect("the dialog opens");
    assert!(d.pattern.contains("old-sketches"), "{}", d.pattern);
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
}

#[test]
fn the_sheet_says_what_the_keys_do_while_a_list_has_the_keyboard() {
    let (_, mut h) = preview(|_| {});
    h.get_by_label(CLICKS);
    assert!(h.query_by_label(KEYS).is_none());
    enter(&mut h, "Changed");
    h.get_by_label(KEYS);
    assert!(h.query_by_label(CLICKS).is_none());
    press(&mut h, Key::Tab);
    h.get_by_label(CLICKS);
}

#[test]
fn a_line_out_of_sight_comes_into_view_when_the_keyboard_reaches_it() {
    let (_, mut h) = preview(|p| {
        for n in 0..60 {
            let rel = format!("notes/n{n:02}.md");
            p.folders[0].plan.changes.push(changed(&rel));
        }
    });
    let seen = |h: &H| {
        let line = h.get_by_role_and_label(Role::CheckBox, "notes/n59.md, in app");
        let (top, bottom) = (button(h, "Ignore files…"), button(h, "Cancel"));
        line.rect().top() >= top.rect().bottom() && line.rect().bottom() <= bottom.rect().top()
    };
    assert!(!seen(&h), "the last line starts below the list's window");
    enter(&mut h, "Changed");
    press(&mut h, Key::End);
    assert_eq!(focused_name(&h), "notes/n59.md, in app");
    assert!(seen(&h));
    press(&mut h, Key::Home);
    assert!(!seen(&h));
}
