//! A transfer's preview by keyboard: a list is one stop, the arrows move
//! through its lines, Space ticks, Enter opens, and Tab goes on to the
//! current line's "Ignore…".

use crate::ui_support::a11y::{focused_name, takes_focus};
use crate::ui_support::preview::{H, KEYS, button, enter, open, press, preview, stops, tick};
use crate::ui_support::{FakeBackend, changed, ui_harness, with_drawings};
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::viewer::Copies;

const CLICKS: &str = "Untick a line to leave it as it is on Desktop Swift Heron this time. Click \
                      a file to see both copies.";

#[test]
fn a_list_is_one_stop_and_the_ignore_of_its_current_line_another() {
    let (_, mut h) = preview(|_| {});
    let want = [
        "Explain a path…",
        "Find files",
        "Tick all",
        "Untick all",
        "Removed there (313 files)",
        "todo.txt, in app",
        "Ignore todo.txt in app…",
        "Changed (1 file, 1 unticked)",
        "README.md (newer on Desktop Swift Heron), in app",
        "Ignore README.md in app…",
        "Added (4 files)",
        "Timestamp only (1 file)",
        "Skipped (1 file)",
        "Tour · Preview",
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

/// Under the lists is the button that starts the transfer. From a line's
/// "Ignore…" the arrows went there, and Enter, which opens the file of a
/// line, then started it.
#[test]
fn from_a_lines_ignore_the_arrows_go_on_through_the_lines() {
    let (fake, mut h) = preview(|_| {});
    let (first, last) = (
        "README.md (newer on Desktop Swift Heron), in app",
        "plants.json, in app",
    );
    enter(&mut h, "Changed");
    press(&mut h, Key::Tab);
    assert_eq!(focused_name(&h), "Ignore README.md in app…");
    press(&mut h, Key::ArrowDown);
    assert_eq!(focused_name(&h), last);
    press(&mut h, Key::Tab);
    press(&mut h, Key::ArrowUp);
    assert_eq!(focused_name(&h), first);
    // Past the end there is no line, and nothing else either.
    press(&mut h, Key::End);
    press(&mut h, Key::Tab);
    for key in [Key::ArrowDown, Key::PageDown, Key::End] {
        press(&mut h, key);
        assert_eq!(focused_name(&h), "Ignore plants.json in app…", "{key:?}");
    }
    press(&mut h, Key::Home);
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::Enter);
    assert_eq!(fake.actions(), vec![open("plants.json", Copies::Both)]);
}

/// Right went from a line to Cancel and on to that button, and Enter
/// then started the transfer.
#[test]
fn left_and_right_go_between_a_line_and_its_ignore_and_no_further() {
    let (fake, mut h) = preview(|_| {});
    let line = "README.md (newer on Desktop Swift Heron), in app";
    enter(&mut h, "Changed");
    press(&mut h, Key::ArrowLeft);
    assert_eq!(focused_name(&h), line);
    for time in 1..=3 {
        press(&mut h, Key::ArrowRight);
        assert_eq!(focused_name(&h), "Ignore README.md in app…", "Right {time}");
    }
    for time in 1..=2 {
        press(&mut h, Key::ArrowLeft);
        assert_eq!(focused_name(&h), line, "Left {time}");
    }
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::Enter);
    assert_eq!(fake.actions(), vec![open("plants.json", Copies::Both)]);
}

/// Where everything is sent, no line has an "Ignore…" to go to.
#[test]
fn right_stays_on_a_line_that_has_no_ignore() {
    let (fake, mut h) = preview(|p| p.request.send_everything = true);
    enter(&mut h, "Changed");
    for _ in 0..3 {
        press(&mut h, Key::ArrowRight);
        assert_eq!(
            focused_name(&h),
            "README.md (newer on Desktop Swift Heron), in app"
        );
    }
    press(&mut h, Key::Enter);
    assert_eq!(fake.actions(), vec![open("README.md", Copies::Both)]);
}

/// As in a file manager. From a header too, Right went on to Cancel and
/// to the button that starts the transfer.
#[test]
fn right_opens_a_list_from_its_header_and_left_shuts_it() {
    let (fake, mut h) = preview(|_| {});
    let header = "Added (4 files)";
    let open = |h: &H| {
        let node = h.get_by_role_and_label(Role::DisclosureTriangle, header);
        node.accesskit_node().data().is_expanded()
    };
    h.get_by_role_and_label(Role::DisclosureTriangle, header)
        .focus();
    h.run_ok();
    for (key, opens) in [(Key::ArrowRight, true), (Key::ArrowLeft, false)] {
        for time in 1..=3 {
            press(&mut h, key);
            assert_eq!(focused_name(&h), header, "{key:?} {time}");
            assert_eq!(open(&h), Some(opens), "{key:?} {time}");
        }
    }
    press(&mut h, Key::Enter);
    assert_eq!(open(&h), Some(true));
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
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
