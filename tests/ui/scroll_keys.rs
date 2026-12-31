//! Scrolling by keyboard: a control that takes the keyboard out of sight
//! comes into view, and text with more of it than shows takes the keyboard
//! and scrolls with the arrows, Page Up, Page Down, Space, Home and End.

use crate::ui_support::a11y::{focused, focused_name};
use crate::ui_support::batch::id;
use crate::ui_support::seed::now_ms;
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build, sample_preview, with_drawings};
use egui::accesskit::Role;
use egui::{Key, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{ActivityKind, ActivityLine, OutputLine, TransferState, UiState};
use project_transfer::model::Direction;
use project_transfer::net::FilePart;
use project_transfer::ui::App;
use project_transfer::viewer::{Copies, FileAsk, FileView, Opener, Shown};
use std::sync::Arc;

type H = Harness<'static, App>;

/// The app in its usual window, after `set`.
fn app(set: impl FnOnce(&mut UiState)) -> H {
    let fake = FakeBackend::seeded();
    fake.update(set);
    let mut h = build(fake, Box::new(NoPicker), SIZE, 1.0, false);
    h.run_ok();
    h
}

fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_ok();
}

fn click(h: &mut H, label: &str) {
    h.get_by_label(label).click();
    h.run_ok();
}

fn open_activity(h: &mut H) {
    h.get_by_label_contains("Activity").click();
    h.run_ok();
}

/// Puts the keyboard on the text called `name`, as Tab does.
fn enter(h: &mut H, name: &str) {
    h.get_by_role_and_label(Role::ScrollView, name).focus();
    h.run_ok();
}

/// Fails unless what has the keyboard shows: all of a control, and of a
/// list the line the keyboard is on.
fn in_sight(h: &H, tag: &str) {
    let Some(id) = h.ctx.memory(|m| m.focused()) else {
        return;
    };
    let r = h
        .ctx
        .read_response(id)
        .expect("what has the keyboard is drawn");
    let node = focused(h);
    let at = node.as_ref().map_or(r.rect, |n| n.rect());
    // Text that scrolls is said to be as large as what shows of it.
    let text = node
        .as_ref()
        .is_some_and(|n| n.accesskit_node().role() == Role::ScrollView);
    let shows = if text {
        at
    } else {
        r.interact_rect.expand(1.0)
    };
    let window = Rect::from_min_size(egui::Pos2::ZERO, SIZE.into());
    assert!(
        shows.contains_rect(at) && window.contains_rect(at),
        "{tag}: {} is at {at:?}, and what shows is {:?}",
        focused_name(h),
        r.interact_rect
    );
}

/// Goes round every stop of `h` once, and fails at one out of sight.
fn every_stop_shows(h: &mut H, tag: &str) {
    let mut first = None;
    for n in 0..150 {
        press(h, Key::Tab);
        in_sight(h, &format!("{tag}, stop {n}"));
        let at = h.ctx.memory(|m| m.focused());
        if n > 0 && at == first {
            return;
        }
        first = first.or(at);
    }
    panic!("{tag}: Tab never came round");
}

#[test]
fn tab_brings_what_it_stops_at_into_view() {
    every_stop_shows(&mut app(|_| {}), "the window");
    let mut h = app(|_| {});
    click(&mut h, "Settings");
    every_stop_shows(&mut h, "Settings");
    let mut h = app(with_drawings);
    every_stop_shows(&mut h, "a preview");
}

#[test]
fn shift_tab_brings_what_it_stops_at_into_view() {
    let mut h = app(|_| {});
    click(&mut h, "Settings");
    for n in 0..60 {
        h.key_press_modifiers(egui::Modifiers::SHIFT, Key::Tab);
        h.run_ok();
        in_sight(&h, &format!("Settings, {n} stops back"));
    }
}

#[test]
fn helps_text_takes_the_keyboard_and_the_keys_scroll_it() {
    let mut h = app(|_| {});
    click(&mut h, "Help");
    click(&mut h, "Complete version");
    let top = |h: &H| h.get_by_label("Copy instructions").rect().top();
    let start = top(&h);
    enter(&mut h, "Help text");
    assert_eq!(focused_name(&h), "Help text");
    press(&mut h, Key::ArrowDown);
    assert_eq!(top(&h), start - 20.0);
    press(&mut h, Key::PageDown);
    let paged = top(&h);
    assert!(
        paged < start - 200.0,
        "a page is most of what shows: {paged}"
    );
    press(&mut h, Key::Space);
    assert!(top(&h) < paged - 200.0);
    press(&mut h, Key::PageUp);
    assert_eq!(top(&h), paged);
    press(&mut h, Key::End);
    let end = top(&h);
    assert!(
        end < start - 2_000.0,
        "the text is thousands of points long: {end}"
    );
    press(&mut h, Key::ArrowDown);
    assert_eq!(top(&h), end);
    press(&mut h, Key::Home);
    assert_eq!(top(&h), start);
    // The arrows scrolled; the keyboard stayed.
    assert_eq!(focused_name(&h), "Help text");
}

#[test]
fn help_opens_with_the_keyboard_on_its_topics_then_its_text() {
    let mut h = app(|_| {});
    click(&mut h, "Help");
    // A sheet that opens gives the keyboard to its first stop: the topic
    // shown, then the others, then the text before what is in it.
    assert_eq!(focused_name(&h), "Control API");
    press(&mut h, Key::Tab);
    assert_eq!(focused_name(&h), "Keyboard, screen readers and text size");
    press(&mut h, Key::Tab);
    assert_eq!(focused_name(&h), "Project guide");
    press(&mut h, Key::Tab);
    assert_eq!(focused_name(&h), "Tours");
    press(&mut h, Key::Tab);
    assert_eq!(focused_name(&h), "Search help");
    press(&mut h, Key::Tab);
    assert_eq!(focused_name(&h), "Help text");
    for next in ["Short version", "Complete version", "Copy instructions"] {
        press(&mut h, Key::Tab);
        assert_eq!(focused_name(&h), next);
    }
}

/// A file of `lines` lines, each saying which it is.
fn file(lines: usize, changed: usize) -> Option<Result<FilePart, String>> {
    let line = |n: usize| match n == changed {
        true => format!("line {n} of the file, changed\n"),
        false => format!("line {n} of the file\n"),
    };
    let text: String = (1..=lines).map(line).collect();
    Some(Ok(FilePart {
        size: text.len() as u64,
        mtime_ms: 0,
        bytes: text.into_bytes(),
    }))
}

/// The sample preview with a file of 150 lines open in the viewer.
fn viewing() -> H {
    let ask = FileAsk {
        peer: id(2),
        project: id(10),
        folder: id(20),
        local_root: "/Users/jdoe/Dev/garden-planner/app".into(),
        rel: "README.md".into(),
        copies: Copies::Both,
        opener: Opener::Preview(Direction::Push),
    };
    app(|s| {
        s.transfer = TransferState::Ready(sample_preview(s));
        s.file_view = Some(FileView {
            ask,
            opened: 1,
            shown: Some(Arc::new(Shown::build(file(150, 0), file(150, 70)))),
        });
    })
}

#[test]
fn the_viewers_panes_take_the_keyboard_and_the_keys_scroll_both() {
    let mut h = viewing();
    let both = |h: &H, line: &str| h.query_all_by_label(line).count() == 2;
    // It opens at the first difference, line 70.
    assert!(both(&h, "Line 69: line 69 of the file"));
    enter(&mut h, "README.md here");
    press(&mut h, Key::Home);
    assert!(both(&h, "Line 1: line 1 of the file"));
    assert!(!both(&h, "Line 60: line 60 of the file"));
    press(&mut h, Key::PageDown);
    assert!(
        !both(&h, "Line 1: line 1 of the file"),
        "a page down leaves the top"
    );
    press(&mut h, Key::End);
    assert!(both(&h, "Line 150: line 150 of the file"));
    press(&mut h, Key::Home);
    assert!(both(&h, "Line 1: line 1 of the file"));
    // The other pane is a stop of its own, and moves both as well.
    enter(&mut h, "README.md on Desktop Swift Heron");
    press(&mut h, Key::End);
    assert!(both(&h, "Line 150: line 150 of the file"));
}

#[test]
fn the_activity_list_takes_the_keyboard_once_it_has_more_than_shows() {
    let mut h = app(|s| s.activity.truncate(1));
    open_activity(&mut h);
    // One line shows whole: nothing to scroll, so nothing to stop at.
    let list = |h: &H| {
        h.query_by_role_and_label(Role::ScrollView, "Activity list")
            .is_some()
    };
    assert!(!list(&h));
    let mut h = app(|s| {
        s.activity = (0..40)
            .map(|n| ActivityLine {
                at_ms: now_ms() - 1_000 * (40 - n),
                text: format!("Thing number {n} happened."),
                kind: ActivityKind::Info,
            })
            .collect();
    });
    open_activity(&mut h);
    // A line's name starts with its time.
    let first = |h: &H| {
        h.get_by_label_contains("Thing number 0 happened.")
            .rect()
            .top()
    };
    let last = |h: &H| {
        h.get_by_label_contains("Thing number 39 happened.")
            .rect()
            .bottom()
    };
    // The newest line is at the bottom, in sight; the oldest is not.
    assert!(last(&h) <= SIZE[1] && first(&h) < last(&h) - 170.0);
    enter(&mut h, "Activity list");
    press(&mut h, Key::Home);
    assert!(last(&h) > SIZE[1], "the newest has left the window");
    let top = first(&h);
    press(&mut h, Key::ArrowDown);
    assert_eq!(first(&h), top - 20.0);
}

#[test]
fn a_commands_output_takes_the_keyboard_once_it_has_more_than_shows() {
    let mut h = app(|s| {
        let run = s.command_runs.get_mut(&id(30)).expect("the seeded run");
        run.lines = (0..40)
            .map(|n| OutputLine::new(false, format!("output line {n}")))
            .collect();
    });
    let first = |h: &H| h.get_by_label("output line 0").rect().top();
    let start = first(&h);
    enter(&mut h, "Output of Install git hooks");
    press(&mut h, Key::Home);
    assert!(first(&h) > start, "it starts at its newest line, the last");
    let top = first(&h);
    press(&mut h, Key::ArrowDown);
    assert_eq!(first(&h), top - 20.0);
}
