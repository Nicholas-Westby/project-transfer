//! The sheet that asks for approval of another computer's run shows what
//! that computer supplies once its user wants to see it: each value and
//! each file under its input, called as a run sheet calls it. A file shows
//! in place, and nothing of one is read before that.

use crate::ui_support::remote::DESKTOP;
use crate::ui_support::{FakeBackend, SIZE, SMALLEST, pictures, run_files};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{By, NodeT, Queryable};
use project_transfer::core::{Approval, Given, Supplied};
use project_transfer::pictures::still;
use project_transfer::run_files::Previews;
use project_transfer::ui::{App, Backend};
use std::path::{Path, PathBuf};

const SHOW: &str = "Show input values and files";

fn value(name: &str, value: &str) -> Supplied {
    Supplied {
        name: name.into(),
        given: Given::Value(value.into()),
    }
}

struct Sheet {
    h: Harness<'static, App>,
    previews: Previews,
}

impl Sheet {
    fn new(supplied: Vec<Supplied>) -> Sheet {
        let fake = FakeBackend::seeded();
        fake.update(|s| {
            let p = &s.projects[0];
            let mut ask = Approval::new(DESKTOP, "Desktop Swift Heron", p, &p.commands[1]);
            ask.supplied = supplied;
            s.approvals.push(ask.into());
        });
        let previews = fake.snapshot().previews;
        Sheet {
            h: crate::ui_support::ui_harness(fake),
            previews,
        }
    }

    /// The sheet with `supplied` shown.
    fn shown(supplied: Vec<Supplied>) -> Sheet {
        let mut sheet = Sheet::new(supplied);
        sheet.click(SHOW);
        sheet
    }

    fn click(&mut self, name: &str) {
        self.h.get_by_label(name).click_accesskit();
        run_files::until_read(&mut self.h, &self.previews);
    }

    fn has(&self, words: &str) -> bool {
        self.h.query_all_by_label_contains(words).next().is_some()
    }

    /// The words in the frame headed `input`.
    fn framed(&self, input: &str) -> Vec<String> {
        let frame = self.h.get(By::new().role(Role::Group).label(input));
        let words = frame.query_all_by_role(Role::Label);
        let said = words.filter_map(|w| w.accesskit_node().value());
        said.filter(|w| w != input).collect()
    }
}

fn home() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn all(dir: &Path, files: &[(&str, &[u8])]) -> Vec<PathBuf> {
    let each = files
        .iter()
        .map(|(name, bytes)| run_files::write(dir, name, bytes));
    each.collect()
}

#[test]
fn each_value_and_file_stands_under_its_input() {
    let dir = home();
    let report = all(
        dir.path(),
        &[("notes for the release.md", b"Ready\nTell the others\n")],
    );
    let shots = all(
        dir.path(),
        &[
            ("home.png", &pictures::icon(24, [90; 3])),
            ("all.zip", run_files::ZIP),
        ],
    );
    let sheet = Sheet::shown(vec![
        value("Host of step 1", "10.0.0.7"),
        run_files::supplied("Report of step 4", &report),
        run_files::supplied("Shots of step 5", &shots),
    ]);
    assert!(sheet.has("Desktop Swift Heron supplies 3 inputs, with 3 files."));
    assert_eq!(sheet.framed("Host of step 1"), ["10.0.0.7"]);
    assert_eq!(
        sheet.framed("Report of step 4"),
        ["notes for the release.md", "Text, 2 lines · 22 bytes"]
    );
    let shots = sheet.framed("Shots of step 5");
    assert_eq!(shots[0], "home.png");
    assert!(shots[1].starts_with("24 × 24 PNG · "), "{shots:?}");
    let zip = "ZIP archive, can't be shown here · 26 bytes";
    assert_eq!(shots[2..], ["all.zip", zip]);
}

/// The app's own words, so out of the frames the other computer's go in.
#[test]
fn an_input_left_empty_says_so() {
    let sheet = Sheet::shown(vec![value("Notes", ""), run_files::supplied("Shots", &[])]);
    assert!(sheet.has("Desktop Swift Heron supplies 2 inputs."));
    sheet.h.get_by_label("Notes: left empty");
    sheet.h.get_by_label("Shots: no files");
    let frames = sheet
        .h
        .query_all(By::new().role(Role::Group).label("Notes"));
    assert_eq!(frames.count(), 0);
}

/// A second line could read as another input with another value.
#[test]
fn a_value_cannot_pass_for_another_input() {
    let sheet = Sheet::shown(vec![value("Notes", "fine\nHost: 10.0.0.9")]);
    assert!(sheet.has("Desktop Swift Heron supplies 1 input."));
    assert_eq!(sheet.framed("Notes"), ["fine\nHost: 10.0.0.9"]);
}

#[test]
fn nothing_of_a_file_is_read_before_its_user_wants_to_see_it() {
    let dir = home();
    let files = all(dir.path(), &[("a.txt", b"one"), ("b.txt", b"two")]);
    let mut sheet = Sheet::new(vec![run_files::supplied("Notes", &files)]);
    run_files::until_read(&mut sheet.h, &sheet.previews);
    assert!(files.iter().all(|f| sheet.previews.read_of(f).is_none()));
    sheet.click(SHOW);
    assert!(files.iter().all(|f| sheet.previews.read_of(f).is_some()));
    // Away from the window, they are hidden, and what was read is gone.
    sheet.h.input_mut().focused = false;
    sheet.h.run_ok();
    assert!(!sheet.has("a.txt"));
    assert!(files.iter().all(|f| sheet.previews.read_of(f).is_none()));
}

#[test]
fn a_text_and_a_picture_show_in_place() {
    let files = run_files::release();
    let mut sheet = Sheet::shown(vec![run_files::supplied("Plans", &files)]);
    assert!(!sheet.has("Beds can be turned"));
    let expanded = |sheet: &Sheet, name: &str| {
        let button = sheet.h.get_by_role_and_label(Role::Button, name);
        button.accesskit_node().data().is_expanded()
    };
    assert_eq!(
        expanded(&sheet, "View release-notes.md for Plans"),
        Some(false)
    );
    sheet.click("View release-notes.md for Plans");
    assert!(sheet.has("Line 7: - Beds can be turned"));
    assert_eq!(
        expanded(&sheet, "Hide release-notes.md for Plans"),
        Some(true)
    );
    sheet.click("View login.png for Plans");
    let picture = "login.png, a PNG picture, 1280 by 800";
    sheet.h.get_by_role_and_label(Role::Image, picture);
    // Both show until each is hidden.
    assert!(sheet.has("Line 7: - Beds can be turned"));
    sheet.click("Hide release-notes.md for Plans");
    assert!(!sheet.has("Beds can be turned"));
    sheet.h.get_by_role_and_label(Role::Image, picture);
    // There is nothing to show of these. Of a video that was sent, Linux
    // finds that out only once its user asks.
    assert!(!sheet.has("View plans.zip"));
    let video = "View how to turn a bed.mp4 for Plans";
    assert_ne!(sheet.has(video), still::APART);
    if !still::APART {
        sheet.click(video);
    }
    assert!(sheet.has("MP4 video, can't be shown here"));
}

/// It is less to read than the click would take. Hidden, it stays so.
#[test]
fn one_short_text_shows_at_once() {
    let dir = home();
    let files = all(
        dir.path(),
        &[("notes.txt", b"Tell the others\nonce it is up")],
    );
    let mut sheet = Sheet::shown(vec![
        value("Host", "10.0.0.7"),
        run_files::supplied("Notes", &files),
    ]);
    assert!(sheet.has("Line 2: once it is up"));
    sheet.click("Hide notes.txt for Notes");
    assert!(!sheet.has("once it is up"));
}

/// What a person can't see in a text, or takes for something else in a
/// script, shows as what it is.
#[test]
fn a_file_hides_nothing_from_whoever_reads_it() {
    let dir = home();
    let odd = "one\u{200b}two\nthree\u{8}four\nр is no p";
    let files = all(
        dir.path(),
        &[("notes.txt", odd.as_bytes()), ("run.sh", odd.as_bytes())],
    );
    let mut sheet = Sheet::shown(vec![run_files::supplied("Files", &files)]);
    let markers = |sheet: &Sheet, code: &str| {
        let all = sheet.h.query_all_by_label_contains(code);
        all.filter(|n| n.accesskit_node().role_description() == Some("marker"))
            .count()
    };
    sheet.click("View notes.txt for Files");
    assert_eq!(markers(&sheet, "U+200B"), 1);
    assert_eq!(markers(&sheet, "U+0008"), 1);
    assert_eq!(markers(&sheet, "U+0440"), 0, "it is a letter of a text");
    sheet.click("Hide notes.txt for Files");
    sheet.click("View run.sh for Files");
    assert_eq!(markers(&sheet, "U+0440"), 1);
}

#[test]
fn a_name_says_what_is_hidden_in_it_too() {
    let dir = home();
    // As its own computer has it, which let it through.
    let mut supplied = run_files::supplied("Files", &all(dir.path(), &[("a.txt", b"one")]));
    let Given::Files(files) = &mut supplied.given else {
        unreachable!()
    };
    files[0].name = "report\u{202e}fdp.txt".into();
    let sheet = Sheet::shown(vec![supplied]);
    assert!(sheet.has("U+202E"));
}

/// A long file in sight is no reason to draw more than shows.
#[test]
fn a_cut_text_says_how_much_of_it_shows() {
    let dir = home();
    let long = "a line of a log\n".repeat(5_000);
    let files = all(
        dir.path(),
        &[("run.log", long.as_bytes()), ("b.txt", b"two")],
    );
    let mut sheet = Sheet::shown(vec![run_files::supplied("Logs", &files)]);
    sheet.click("View run.log for Logs");
    let cut = "Only the first 3,000 of 5,000 lines show here.";
    assert!(!sheet.has(cut), "the button under it says it");
    sheet.click("Show the first 3,000 lines of run.log for Logs");
    assert!(sheet.has(cut));
}

/// Whoever looks through what came with a request sees how long there is
/// left for that.
#[test]
fn the_time_left_stays_in_sight_however_much_a_request_shows() {
    for size in [SIZE, SMALLEST] {
        let files = run_files::release();
        let mut sheet = Sheet::new(vec![run_files::supplied("Plans", &files)]);
        sheet.h.set_size(size.into());
        sheet.h.run_ok();
        let at = |sheet: &Sheet, label| sheet.h.get_by_label_contains(label).rect();
        let clear = |sheet: &Sheet| {
            let (left, buttons) = (at(sheet, "Expires in "), at(sheet, "Approve once"));
            assert!(left.bottom() < buttons.top(), "{size:?}: {left:?}");
            assert!(left.top() > buttons.top() - 50.0, "{size:?}: {left:?}");
            assert!(buttons.bottom() < size[1], "{size:?}: {buttons:?}");
        };
        clear(&sheet);
        sheet.h.get_by_label(SHOW).scroll_to_me();
        sheet.h.run_ok();
        sheet.click(SHOW);
        sheet.click("View login.png for Plans");
        clear(&sheet);
    }
}

#[test]
fn a_file_is_opened_with_the_keyboard_which_stays_on_it() {
    let files = run_files::release();
    let mut sheet = Sheet::shown(vec![run_files::supplied("Plans", &files)]);
    let button = sheet.h.get_by_label("View login.png for Plans");
    button.focus();
    sheet.h.run_ok();
    for (now, shows) in [
        ("Hide login.png for Plans", true),
        ("View login.png for Plans", false),
    ] {
        sheet.h.key_press(egui::Key::Enter);
        sheet.h.run_ok();
        let button = sheet.h.get_by_label(now).accesskit_node();
        assert!(button.is_focused(), "the keyboard left {now}");
        assert_eq!(sheet.has("login.png, a PNG picture"), shows);
    }
}
