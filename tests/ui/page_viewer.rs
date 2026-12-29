//! The files on a project's page, each with a link that shows what changed
//! in it, and the viewer that this opens over the page.

use crate::cards::click;
use crate::cards_sides::with_list;
use crate::ui_support::a11y::focused_name;
use crate::ui_support::shots::home::listed;
use crate::ui_support::shots::page_viewer::over_the_page;
use crate::ui_support::{FakeBackend, SIZE, SMALLEST, ui_harness};
use egui::Key;
use egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, TransferState};
use project_transfer::model::Direction;
use project_transfer::transfer::TransferRequest;
use project_transfer::transfer::changed::Edit;
use project_transfer::transfer::check::Side;
use project_transfer::ui::{App, Backend};
use project_transfer::viewer::{Copies, FileAsk, Opener};
use std::sync::Arc;

type H = Harness<'static, App>;

const HERE: Opener = Opener::Page(Some(Side::Here));
const THERE: Opener = Opener::Page(Some(Side::There));
const SVG: &str = "assets/plans/a-long-folder-name-for-the-allotment/north-bed.svg";

/// The file the window asked for last.
fn opened(fake: &FakeBackend) -> FileAsk {
    match fake.actions().pop() {
        Some(Action::OpenFile(ask)) => ask,
        other => panic!("{other:?}"),
    }
}

fn off(h: &H, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

#[test]
fn each_file_has_a_link_that_shows_the_copies_there_are() {
    let fake = listed(0);
    let mut h = ui_harness(fake.clone());
    for (link, copies, opener) in [
        ("Diff src/beds/layout.rs", Copies::Both, HERE),
        ("View src/beds/rotation.rs", Copies::Here, HERE),
        ("View docs/old-sketch.md", Copies::There, HERE),
        ("Diff README.md", Copies::Both, THERE),
        (&format!("Diff {SVG}"), Copies::Both, THERE),
        ("Diff Cargo.toml", Copies::Both, Opener::Page(None)),
    ] {
        click(&mut h, link);
        let ask = opened(&fake);
        assert!(link.ends_with(&ask.rel), "{link}: {}", ask.rel);
        assert_eq!((ask.copies, ask.opener), (copies, opener), "{link}");
        let s = fake.snapshot();
        let p = &s.projects[0];
        assert_eq!((ask.project, ask.folder), (p.id, p.folders[0].id));
        assert_eq!(Some(&ask.local_root), p.folders[0].local_path.as_ref());
        assert_eq!(Some(ask.peer), s.selected_peer);
    }
    // A click on one ticks nothing.
    let line = h.get_by_label("src/beds/layout.rs, changed");
    assert_eq!(line.accesskit_node().toggled(), Some(Toggled::True));
}

/// Its line stands for a whole history, which is no file to show.
#[test]
fn a_repository_has_no_link() {
    let fake = with_list(|l| {
        l.here[0].rel = ".git".into();
        l.here[1].rel = "lib/seeds/.git".into();
        l.here[1].edit = Edit::Changed;
    });
    let mut h = ui_harness(fake);
    h.run_ok();
    h.get_by_label(".git, changed");
    h.get_by_label("lib/seeds/.git, changed");
    assert!(h.query_by_label_contains("Diff .git").is_none());
    assert!(h.query_by_label_contains("Diff lib").is_none());
    h.get_by_label("View docs/old-sketch.md");
}

#[test]
fn it_says_who_changed_the_file_and_what_its_card_does_with_it() {
    let fake = listed(0);
    let mut h = ui_harness(fake.clone());
    for (rel, by, note, tags) in [
        (
            "src/beds/layout.rs",
            Some(Side::Here),
            "Changed on this computer since the last transfer.",
            &["Changed"][..],
        ),
        (
            "src/beds/rotation.rs",
            Some(Side::Here),
            "New on this computer since the last transfer. The push copies it to Desktop Swift \
             Heron.",
            &["New"],
        ),
        (
            "docs/old-sketch.md",
            Some(Side::Here),
            "Removed on this computer since the last transfer. The push removes it on Desktop \
             Swift Heron too.",
            &[],
        ),
        (
            "README.md",
            Some(Side::There),
            "Changed on Desktop Swift Heron since the last transfer.",
            &["Changed"],
        ),
        (
            "Cargo.toml",
            None,
            "Changed on both computers since the last transfer. One copy can replace the other.",
            &["Changed", "Changed"],
        ),
    ] {
        over_the_page(&fake, rel, by);
        h.run_ok();
        h.get_by_label(note);
        let said = |tag| h.query_all_by_label(tag).count();
        let all = said("Changed") + said("New");
        assert_eq!(all, tags.len(), "{rel}");
        assert!(tags.iter().all(|t| said(t) > 0), "{rel}: {tags:?}");
        // Nothing is sent by looking at it.
        assert!(h.query_by_label("Sent").is_none() && h.query_by_label("Replaced").is_none());
        let include = h.query_by_label_contains("Include this file in the ");
        assert_eq!(include.is_some(), by.is_some(), "{rel}");
    }
}

#[test]
fn its_box_is_the_box_of_the_files_line() {
    let fake = listed(0);
    let mut h = ui_harness(fake.clone());
    over_the_page(&fake, "src/beds/layout.rs", Some(Side::Here));
    h.run_ok();
    click(&mut h, "Include this file in the push");
    h.get_by_label(
        "Changed on this computer since the last transfer. It is unticked, so the push leaves it \
         out.",
    );
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    fake.update(|s| s.file_view = None);
    h.run_ok();
    let line = |h: &H| {
        let line = h.get_by_label("src/beds/layout.rs, changed");
        line.accesskit_node().toggled()
    };
    assert_eq!(line(&h), Some(Toggled::False));
    h.get_by_label_contains("Push 1 change, delete 1 file");
    over_the_page(&fake, "src/beds/layout.rs", Some(Side::Here));
    h.run_ok();
    click(&mut h, "Include this file in the push");
    fake.update(|s| s.file_view = None);
    h.run_ok();
    assert_eq!(line(&h), Some(Toggled::True));
}

/// Also those that the card folds away.
#[test]
fn the_files_of_a_card_are_gone_through_one_by_one() {
    for size in [SIZE, SMALLEST, [600.0, 400.0], [450.0, 300.0]] {
        let fake = listed(20);
        let mut h = ui_harness(fake.clone());
        h.set_size(size.into());
        over_the_page(&fake, "src/beds/layout.rs", Some(Side::Here));
        h.run_ok();
        h.get_by_label("File 1 of 23");
        assert!(off(&h, "Previous file") && !off(&h, "Next file"));
        let at = h.get_by_label("Next file").rect();
        click(&mut h, "Next file");
        let ask = opened(&fake);
        assert_eq!(ask.rel, "src/beds/rotation.rs");
        assert_eq!((ask.copies, ask.opener), (Copies::Here, HERE));
        over_the_page(&fake, "data/samples/sample-019.csv", Some(Side::Here));
        h.run_ok();
        h.get_by_label("File 23 of 23");
        assert!(off(&h, "Next file"));
        // They stay under the pointer.
        let now = h.get_by_label("Next file").rect();
        assert!(
            (now.center() - at.center()).length() < 1.0,
            "{at:?} {now:?}"
        );
        click(&mut h, "Previous file");
        assert_eq!(opened(&fake).rel, "data/samples/sample-018.csv");
        assert!(h.get_by_label("Close").rect().bottom() < size[1]);
    }
}

#[test]
fn the_only_file_of_a_card_has_none_beside_it() {
    let fake = listed(0);
    let mut h = ui_harness(fake.clone());
    over_the_page(&fake, "Cargo.toml", None);
    h.run_ok();
    assert!(h.query_by_label("Next file").is_none());
    assert!(h.query_by_label("File 1 of 1").is_none());
}

/// It starts on what the file was opened for, and goes on from file to file.
#[test]
fn the_keyboard_goes_from_file_to_file() {
    let fake = listed(0);
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Diff src/beds/layout.rs").focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    over_the_page(&fake, "src/beds/layout.rs", Some(Side::Here));
    h.run_ok();
    assert_eq!(focused_name(&h), "Next difference");
    h.get_by_label("Next file").focus();
    h.run_ok();
    for rel in ["src/beds/rotation.rs", "docs/old-sketch.md"] {
        h.key_press(Key::Enter);
        h.run_ok();
        assert_eq!(opened(&fake).rel, rel);
        over_the_page(&fake, rel, Some(Side::Here));
        h.run_ok();
        assert_eq!(focused_name(&h), "Next file", "{rel}");
    }
    assert!(off(&h, "Next file"), "at the last one");
    h.key_press(Key::Escape);
    h.run_ok();
    assert_eq!(fake.actions().pop(), Some(Action::CloseFile));
    fake.update(|s| s.file_view = None);
    h.run_ok();
    assert_eq!(focused_name(&h), "Diff src/beds/layout.rs");
}

/// The next check may find it as it was, or another one before it.
#[test]
fn a_file_that_went_off_the_list_stays_open_with_what_was_beside_it() {
    // In the order that a check leaves them in.
    let fake = with_list(|l| l.here.sort_by(|a, b| a.rel.cmp(&b.rel)));
    let mut h = ui_harness(fake.clone());
    over_the_page(&fake, "src/beds/layout.rs", Some(Side::Here));
    h.run_ok();
    h.get_by_label("File 2 of 3");
    fake.update(|s| {
        let id = s.projects[0].id;
        let list = &mut s.changes.checked.get_mut(&id).unwrap().list;
        let files = &mut Arc::make_mut(list).here;
        files.retain(|l| !l.rel.contains("layout"));
    });
    h.run_ok();
    assert!(h.query_by_label_contains("File ").is_none());
    assert!(h.query_by_label_contains("Include this file").is_none());
    assert!(!off(&h, "Previous file") && !off(&h, "Next file"));
}

/// The transfer waits as it does for any sheet its user has open.
#[test]
fn a_transfer_that_a_program_asked_for_shows_once_the_file_is_closed() {
    let fake = listed(0);
    let mut h = ui_harness(fake.clone());
    over_the_page(&fake, "src/beds/layout.rs", Some(Side::Here));
    fake.update(|s| {
        s.transfer = TransferState::Preparing;
        s.by_program = Some(TransferRequest {
            peer: s.peers[0].peer.id,
            project: s.projects[0].id,
            direction: Direction::Pull,
            send_everything: false,
            only_chosen: false,
        });
    });
    h.run_steps(4);
    h.get_by_label("Next difference");
    assert!(h.query_by_label("Comparing folders").is_none());
    fake.update(|s| s.file_view = None);
    h.run_steps(4);
    h.get_by_label("Comparing folders");
}

#[test]
fn it_closes_once_the_computer_or_the_project_is_gone() {
    for project in [false, true] {
        let fake = listed(0);
        let mut h = ui_harness(fake.clone());
        over_the_page(&fake, "src/beds/layout.rs", Some(Side::Here));
        h.run_ok();
        fake.update(|s| match project {
            true => _ = s.projects.remove(0),
            false => _ = s.peers.remove(0),
        });
        h.run_steps(3);
        assert!(h.query_by_label("Next difference").is_none());
        assert!(fake.actions().contains(&Action::CloseFile));
    }
}

/// A sheet that went blank between two files would flicker.
#[test]
fn the_file_before_shows_until_the_next_is_read() {
    let fake = listed(0);
    let mut h = ui_harness(fake.clone());
    over_the_page(&fake, "src/beds/layout.rs", Some(Side::Here));
    h.run_ok();
    let close = h.get_by_label("Close").rect();
    over_the_page(&fake, "src/beds/rotation.rs", Some(Side::Here));
    let whole = fake.snapshot().file_view.unwrap();
    fake.update(|s| s.file_view.as_mut().unwrap().shown = None);
    // By this clock, as each pass of a frame counts for a quarter of a second
    // by the harness's own.
    let now = h.ctx.input(|i| i.time);
    h.input_mut().time = Some(now);
    h.step();
    // The next one's name, and still the copies of the one before.
    h.get_by_label("File 2 of 3");
    h.get_by_label("Next difference");
    assert_eq!(h.get_by_label("Close").rect(), close);
    h.input_mut().time = Some(now + 0.3);
    h.step();
    assert!(h.query_by_label("Next difference").is_none());
    h.get_by_label_contains("Reading the file here");
    h.input_mut().time = None;
    fake.update(|s| s.file_view = Some(whole));
    h.run_ok();
    assert!(h.query_by_label("Next difference").is_none());
}
