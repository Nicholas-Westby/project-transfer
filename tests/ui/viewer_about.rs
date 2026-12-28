//! What the viewer says over the copies: which file it is, what the copies
//! differ in and whose each is.

use crate::ui_support::SIZE;
use crate::ui_support::a11y::{dialogs, name};
use crate::ui_support::viewer::{H, HERE, THERE, full, pane, reading, rect};
use egui::{Key, Rect};
use egui_kittest::kittest::Queryable;

/// Where the words `label` are in the viewer: the preview behind it has some
/// of them too.
fn over(h: &H, label: &str) -> Rect {
    let sheet = dialogs(h).pop().expect("a sheet");
    sheet.get_by_label(label).rect()
}

/// In a window too short for all of it, it scrolls. The file before may
/// have been left at its end, and this one is read before it shows.
#[test]
fn what_is_said_of_a_file_starts_at_its_top() {
    let about = "About these copies";
    let (here, there) = full(300, 400);
    for size in [[550.0, 360.0], [450.0, 300.0]] {
        let (mut file, mut h) = reading(size, &here, &there);
        let mut tops = Vec::new();
        for _ in 0..2 {
            file.opens();
            h.run_ok();
            file.both();
            h.run_ok();
            tops.push(rect(&h, about).top() - over(&h, "Here").top());
            h.get_by_label(about).focus();
            h.run_ok();
            h.key_press(Key::End);
            h.run_ok();
            let end = rect(&h, about).top() - over(&h, "Here").top();
            assert!(end > tops[0] + 10.0, "{size:?}: it scrolls");
            file.next("README.md", &here, &there);
            h.run_ok();
        }
        assert_eq!(tops[0], tops[1], "{size:?}");
    }
}

/// Its start and its end tell which it is; the sheet's name is all of it.
#[test]
fn a_long_path_leaves_room_for_the_copies_and_the_buttons() {
    let rel = format!("{}/seeds.txt", vec!["a-folder-of-many"; 16].join("/"));
    let (here, there) = full(300, 400);
    for size in [SIZE, [550.0, 360.0], [450.0, 300.0]] {
        let (mut file, mut h) = reading(size, &here, &there);
        let lines = |h: &H, rel: &str| {
            let close = rect(h, "Close");
            assert!(close.bottom() < size[1], "{size:?}: {close:?}");
            let sheet = name(&dialogs(h).pop().expect("a sheet"));
            assert_eq!(sheet, format!("{rel} in app"));
            rect(h, &format!("{rel} here")).height() / 18.0
        };
        file.opens();
        file.both();
        h.run_ok();
        assert!(lines(&h, "README.md") >= 2.0, "{size:?}: a short one");
        file.next(&rel, &here, &there);
        h.run_ok();
        file.opens();
        file.both();
        h.run_ok();
        let lines = lines(&h, &rel);
        assert!(lines >= 2.0, "{size:?}: {lines}");
    }
}

/// Copies that scroll have a bar beside them, which the file after may not.
#[test]
fn whose_a_copy_is_stands_over_it_whatever_was_open_before() {
    let (here, there) = full(300, 400);
    let (mut file, mut h) = reading(SIZE, &here, &there);
    file.opens();
    file.both();
    h.run_ok();
    let beside = |h: &H, copy: f32| {
        // After its mark, which stands over the copy.
        let theirs = over(h, "On Desktop Swift Heron").left() - 20.0;
        assert!((theirs - copy).abs() < 1.0, "{theirs} over {copy}");
    };
    beside(&h, pane(&h, THERE).left());
    assert!(pane(&h, HERE).right() < pane(&h, THERE).left());
    file.next("seeds.bin", "Seeds\0", "Twine\0");
    h.run_ok();
    file.opens();
    file.both();
    h.run_ok();
    let why = "This copy isn't text, so it can't be shown. It is 6 bytes.";
    let copies = h.get_all_by_label(why).map(|c| c.rect().left());
    beside(&h, copies.reduce(f32::max).expect("both copies"));
}
