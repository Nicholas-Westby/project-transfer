//! What shows of the files chosen in a run sheet: each opens in place, says
//! where it is and leaves the keyboard somewhere as it goes.

use super::file_inputs::{LINE, Picker, app, click, prepared, publish};
use crate::ui_support::run_files::until_read;
use crate::ui_support::typed::{open_run, with_release};
use crate::ui_support::{FakeBackend, pictures};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::ui::{App, Backend};
use std::path::Path;
use std::sync::Arc;

/// A window with a run sheet open and `files` chosen for Shots.
fn chosen(files: &[&Path]) -> (Harness<'static, App>, Arc<FakeBackend>) {
    let (fake, _) = with_release(LINE, publish());
    let picker = Picker::default();
    picker.queue(files);
    let mut h = app(fake.clone(), &picker);
    open_run(&mut h);
    click(&mut h, "Add files… for Shots");
    until_read(&mut h, &fake.snapshot().previews);
    (h, fake)
}

#[test]
fn a_chosen_file_shows_in_place_so_one_sees_what_one_sends() {
    let dir = tempfile::tempdir().unwrap();
    let [notes, a, b] = prepared(dir.path());
    std::fs::write(&b, pictures::icon(24, [90; 3])).unwrap();
    let (mut h, _) = chosen(&[&a, &b, &notes]);
    // Nothing opens by itself: whoever chose it knows it.
    assert!(h.query_by_label_contains("ready").is_none());
    // There is nothing to see of a file that isn't what its name says.
    assert!(h.query_by_label("View a.png for Shots").is_none());
    click(&mut h, "View b.png for Shots");
    let picture = "b.png, a PNG picture, 24 by 24";
    h.get_by_role_and_label(Role::Image, picture);
    // The one that shows stays the one that shows.
    click(&mut h, "Remove a.png from Shots");
    h.get_by_role_and_label(Role::Image, picture);
    h.get_by_label("View notes.md for Shots");
    click(&mut h, "Remove b.png from Shots");
    assert!(h.query_by_label(picture).is_none());
    click(&mut h, "View notes.md for Shots");
    h.get_by_label("Line 1: ready");
}

/// With the first one open there is no room under the second for what that
/// opens, so the sheet scrolls: only so far that its name and what hides it
/// again stay over it.
#[test]
fn what_opens_comes_into_view_with_its_name_over_it() {
    let dir = tempfile::tempdir().unwrap();
    let [_, a, b] = prepared(dir.path());
    for shot in [&a, &b] {
        std::fs::write(shot, pictures::plan()).unwrap();
    }
    for (size, fits) in [([1_100.0, 720.0], true), ([760.0, 520.0], false)] {
        let (mut h, _) = chosen(&[&a, &b]);
        h.set_size(size.into());
        h.run();
        click(&mut h, "View a.png for Shots");
        for by_key in [false, true] {
            let view = h.get_by_label("View b.png for Shots");
            if by_key {
                view.focus();
                h.run_ok();
                h.key_press(egui::Key::Enter);
                h.run();
            } else {
                view.scroll_to_me();
                h.run_ok();
                click(&mut h, "View b.png for Shots");
            }
            let picture = h.get_by_label_contains("b.png, a PNG picture").rect();
            let hide = h.get_by_label("Hide b.png for Shots");
            assert_eq!(hide.accesskit_node().is_focused(), by_key);
            let title = h.get_by_role_and_label(Role::Heading, "Run Release").rect();
            let name = h.get_by_label("b.png").rect();
            for rect in [name, hide.rect()] {
                assert!(rect.top() > title.bottom(), "{size:?}: {rect:?}");
                assert!(rect.bottom() < picture.top(), "{size:?}: {rect:?}");
            }
            let cancel = h.get_by_label("Cancel").rect();
            assert_eq!(
                picture.bottom() < cancel.top(),
                fits,
                "{size:?}: {picture:?}"
            );
            click(&mut h, "Hide b.png for Shots");
        }
    }
}

/// What comes after a long text in the sheet stays within reach: only its
/// start shows until its user asks for the rest.
#[test]
fn a_long_text_shows_its_start_and_the_rest_when_asked() {
    let dir = tempfile::tempdir().unwrap();
    let [notes, a, _] = prepared(dir.path());
    let all: Vec<String> = (1..=2_000).map(|n| format!("step {n} done")).collect();
    std::fs::write(&notes, all.join("\n")).unwrap();
    let (mut h, _) = chosen(&[&notes, &a]);
    click(&mut h, "View notes.md for Shots");
    let last = |h: &Harness<'static, App>| h.get_by_label("Remove a.png from Shots").rect().top();
    let rest = "Show all 2,000 lines of notes.md for Shots";
    let less = "Show less of notes.md for Shots";
    let first = last(&h);
    let long = first - h.get_by_label("Hide notes.md for Shots").rect().bottom();
    assert!((2_000.0..6_000.0).contains(&long), "{long} points of it");
    h.get_by_label(rest).focus();
    h.run_ok();
    h.get_by_label("Line 200: step 200 done");
    let seen = h.get_by_label(rest).rect();
    h.key_press(egui::Key::Enter);
    h.run_ok();
    // The same lines are in sight as before, and more under them.
    h.get_by_label("Line 201: step 201 done");
    let line = h.get_by_label("Line 200: step 200 done").rect();
    let off = seen.top() - line.bottom();
    assert!((0.0..24.0).contains(&off), "{seen:?} {line:?}");
    assert!(last(&h) - first > 20_000.0);
    assert!(h.query_by_label(rest).is_none());
    let button = |h: &Harness<'static, App>| {
        let r = h.get_by_label(less);
        (r.rect(), r.accesskit_node().is_focused())
    };
    assert!(button(&h).1, "the keyboard is on nothing");
    // The way back is at the end of it, and in sight where that is then.
    h.key_press(egui::Key::Enter);
    h.run_ok();
    let back = h.get_by_label(rest);
    assert!(back.accesskit_node().is_focused());
    let cancel = h.get_by_label("Cancel").rect();
    let title = h.get_by_role_and_label(Role::Heading, "Run Release").rect();
    let at = back.rect();
    assert!(
        at.top() > title.bottom() && at.bottom() < cancel.top(),
        "{at:?}"
    );
}

#[test]
fn a_name_tells_where_its_file_is_under_the_pointer() {
    let dir = tempfile::tempdir().unwrap();
    let [notes, ..] = prepared(dir.path());
    let (mut h, _) = chosen(&[&notes]);
    let path = notes.display().to_string();
    assert!(h.query_by_label(&path).is_none());
    let name = h.get_by_label("notes.md").rect().center();
    h.hover_at(name);
    h.run_ok();
    h.get_by_label(&path);
}

#[test]
fn the_keyboard_is_left_somewhere_once_the_last_file_is_off_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let [notes, a, _] = prepared(dir.path());
    let (mut h, _) = chosen(&[&notes, &a]);
    h.get_by_label("Remove notes.md from Shots").focus();
    h.run_ok();
    // The next file's button takes its place, and then the one above them.
    for next in ["Remove a.png from Shots", "Add files… for Shots"] {
        h.key_press(egui::Key::Enter);
        h.run_ok();
        let has = h.get_by_role_and_label(Role::Button, next);
        assert!(has.accesskit_node().is_focused(), "not on {next}");
    }
}

#[test]
fn the_keyboard_goes_up_from_the_last_of_several_files() {
    let dir = tempfile::tempdir().unwrap();
    let [notes, a, b] = prepared(dir.path());
    let (mut h, _) = chosen(&[&notes, &a, &b]);
    h.get_by_label("Remove b.png from Shots").focus();
    h.run_ok();
    for next in ["Remove a.png from Shots", "Remove notes.md from Shots"] {
        h.key_press(egui::Key::Enter);
        h.run_ok();
        let has = h.get_by_role_and_label(Role::Button, next);
        assert!(has.accesskit_node().is_focused(), "not on {next}");
    }
}
