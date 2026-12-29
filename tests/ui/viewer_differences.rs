//! The viewer tells what differs without colour: a mark and a number on
//! each line, a sentence counting the differences, and buttons that bring
//! each into view.

use crate::ui_support::{FakeBackend, NoPicker, SIZE, build, sample_preview};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::TransferState;
use project_transfer::model::{Direction, ThemeChoice};
use project_transfer::net::FilePart;
use project_transfer::ui::App;
use project_transfer::viewer::{Copies, FileAsk, FileView, Opener, Shown};
use std::path::PathBuf;
use std::sync::Arc;

type H = Harness<'static, App>;

fn id(n: u128) -> uuid::Uuid {
    uuid::Uuid::from_u128(n)
}

/// 150 lines here; there, line 7 changed and lines 120 and 121 gone.
fn texts() -> (String, String) {
    let here: Vec<String> = (1..=150).map(|n| format!("line {n} of the file")).collect();
    let mut there = here.clone();
    there[6] = "line 7, changed".into();
    there.drain(119..121);
    (here.join("\n"), there.join("\n"))
}

fn viewing() -> H {
    viewing_in(ThemeChoice::Dark)
}

/// The viewer over `notes.txt`, in `theme`, drawn so it can be rendered.
fn viewing_in(theme: ThemeChoice) -> H {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.me.theme = theme;
        s.transfer = TransferState::Ready(sample_preview(s));
    });
    let (here, there) = texts();
    let part = |t: &str| {
        Some(Ok(FilePart {
            size: t.len() as u64,
            mtime_ms: 0,
            bytes: t.as_bytes().to_vec(),
        }))
    };
    let shown = Shown::build(part(&here), part(&there));
    fake.update(|s| {
        s.file_view = Some(FileView {
            ask: FileAsk {
                peer: id(2),
                project: id(10),
                folder: id(20),
                local_root: PathBuf::from("/Users/jdoe/Dev/garden-planner/app"),
                rel: "notes.txt".into(),
                copies: Copies::Both,
                opener: Opener::Preview(Direction::Push),
            },
            opened: 1,
            shown: Some(Arc::new(shown)),
        })
    });
    let mut h = build(fake, Box::new(NoPicker), SIZE, 2.0, true);
    h.run_ok();
    h
}

#[test]
fn a_sentence_counts_the_differences_and_says_where() {
    let h = viewing();
    h.get_by_label("2 differences: line 7 and lines 120 to 121.");
}

#[test]
fn a_changed_line_says_so_with_its_number() {
    let h = viewing();
    h.get_by_label("Line 7, changed: line 7 of the file");
    h.get_by_label("Line 7, changed: line 7, changed");
    // A line that is the same is said the same in both panes.
    let here = h.get_by_label("notes.txt here");
    here.get_by_label("Line 6: line 6 of the file");
}

#[test]
fn next_difference_brings_a_line_out_of_sight_into_view() {
    let mut h = viewing();
    assert!(
        h.query_by_label("Line 120, only here: line 120 of the file")
            .is_none()
    );
    let next = h.get_by_role_and_label(Role::Button, "Next difference");
    next.click();
    h.run();
    // The first is already in sight: the next is the one further down.
    h.get_by_role_and_label(Role::Button, "Next difference")
        .click();
    h.run();
    let line = h.get_by_label("Line 120, only here: line 120 of the file");
    let pane = h.get_by_label("notes.txt here");
    let (l, p) = (line.rect(), pane.rect());
    assert!(p.contains(l.min) && p.contains(l.max), "{l:?} in {p:?}");
    h.get_by_role_and_label(Role::Button, "Previous difference")
        .click();
    h.run();
    h.get_by_label("Line 7, changed: line 7 of the file");
}

/// Where a line's sign is drawn: just before its text.
fn sign_of(h: &H, label: &str) -> egui::Rect {
    let r = h.get_by_label("notes.txt here").get_by_label(label).rect();
    egui::Rect::from_x_y_ranges(r.left() - 22.0..=r.left() - 4.0, r.y_range())
}

#[test]
fn a_changed_line_has_a_sign_that_stands_out_in_every_theme() {
    use crate::ui_support::pixels::{grab, themes};
    for (tag, theme) in themes() {
        let mut h = viewing_in(theme);
        let pix = grab(&mut h);
        let at = |label: &str| {
            let r = sign_of(&h, label);
            pix.standing_out(r, 2.0, pix.commonest(r, 2.0))
        };
        let changed = at("Line 7, changed: line 7 of the file");
        assert!(changed >= 20, "{tag}: {changed} pixels of the sign");
        let same = at("Line 6: line 6 of the file");
        assert_eq!(same, 0, "{tag}: a sign on a line that is the same");
    }
}
