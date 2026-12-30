//! A file's copies can take a while to read. Nothing in the viewer moves as
//! they come, or while the next file is read.

use super::viewer_pictures::{H, HERE, PLAN};
use crate::ui_support::pictures::{both, icon, plan, plan_longer, plans, video};
use crate::ui_support::viewer::{plain, reading, reading_of, rect};
use crate::ui_support::{SIZE, SMALLEST};
use egui_kittest::kittest::Queryable;
use project_transfer::viewer::Shown;

const THERE: &str = "Reading the copy on Desktop Swift Heron…";
const EITHER: &str = "Reading the file here and on Desktop Swift Heron…";

/// The way back is in sight, at the same place for whoever is about to
/// press it, and so is the picture.
#[test]
fn a_picture_and_the_buttons_stay_as_the_other_copy_comes() {
    let still = |of: Option<&[u8]>| Some(Ok(video(of, 12_400_000)));
    let tour = |there: Option<&[u8]>| Shown::of(still(Some(&plan())), still(there));
    let still_here = "docs/tour.mp4 here, a still from an MP4 video";
    for size in [SIZE, [1240.0, 800.0], [1500.0, 800.0], SMALLEST] {
        for (what, rel, name, copies) in [
            ("as large", PLAN, HERE, plans()),
            ("a still", "docs/tour.mp4", still_here, tour(Some(&plan()))),
            ("no still", "docs/tour.mp4", still_here, tour(None)),
        ] {
            let (file, mut h) = reading_of(size, rel, copies);
            file.here();
            h.run_ok();
            h.get_by_label(THERE);
            // Room for what will be said of it, and no word of that yet. The
            // one is on the page.
            let theirs = |h: &H| h.get_all_by_label("On Desktop Swift Heron").count();
            assert_eq!(theirs(&h), 1);
            let places = |h: &H| [name, "Close"].map(|label| rect(h, label));
            let before = places(&h);
            file.both();
            h.run_ok();
            assert_eq!(theirs(&h), 2);
            assert!(h.query_by_label(THERE).is_none());
            assert_eq!(places(&h), before, "{what} in {size:?}");
        }
    }
}

/// Two that lie over each other are as large as they fit together, which
/// can't be known before. What they are in stays where it is.
#[test]
fn only_a_picture_of_another_size_moves_the_one_here() {
    let name = "docs/plan.png here, a PNG picture, 960 by 600";
    let (file, mut h) = reading_of(SIZE, PLAN, both(&plan(), &plan_longer()));
    file.here();
    h.run_ok();
    let (close, picture) = (rect(&h, "Close"), rect(&h, name));
    file.both();
    h.run_ok();
    h.get_by_label_contains(" Both start at the top left.");
    assert_eq!(rect(&h, "Close"), close);
    let now = rect(&h, name);
    let off = (now.left() - picture.left()).abs();
    assert!(
        off < 20.0 && now.top() <= picture.top(),
        "{picture:?} {now:?}"
    );
}

/// While it is read, which takes longer than the file before it stays in
/// sight.
#[test]
fn the_sheet_is_as_tall_while_the_next_file_is_read() {
    for size in [SIZE, SMALLEST] {
        let (mut file, mut h) = reading_of(size, PLAN, plans());
        file.both();
        h.run_ok();
        let close = rect(&h, "Close");
        file.next_of("docs/plan-old.png", plans());
        file.opens();
        h.run_steps(3);
        h.get_by_label(EITHER);
        assert_eq!(rect(&h, "Close"), close, "nothing is read in {size:?}");
        file.here();
        h.run_ok();
        assert_eq!(rect(&h, "Close"), close, "one copy is in {size:?}");
        file.both();
        h.run_ok();
        assert_eq!(rect(&h, "Close"), close, "both are in {size:?}");
    }
    // It isn't as tall for ever: once the file is there it is as tall as
    // that needs, and the next one goes by that.
    let small = icon(16, [214, 92, 120]);
    let icons = || both(&small, &small);
    let (mut file, mut h) = reading_of(SIZE, PLAN, plans());
    file.both();
    h.run_ok();
    let close = rect(&h, "Close");
    file.next_of("icons/flower.png", icons());
    file.both();
    h.run_ok();
    let lower = rect(&h, "Close");
    assert!(lower.top() < close.top() - 100.0, "{close:?} {lower:?}");
    file.next_of("icons/leaf.png", icons());
    file.opens();
    h.run_steps(3);
    h.get_by_label(EITHER);
    assert_eq!(rect(&h, "Close"), lower);
}

/// The one that opens first has no other before it.
#[test]
fn a_sheet_that_was_closed_leaves_no_room() {
    let (here, there) = plain(300, 0);
    let (mut file, mut h) = reading(SIZE, &here, &there);
    file.opens();
    h.run_steps(3);
    let first = rect(&h, "Close");
    file.both();
    h.run_ok();
    assert!(rect(&h, "Close").top() > first.top() + 200.0);
    file.next("notes.md", &here, &there);
    h.run_steps(3);
    assert!(h.query_by_label("Close").is_none());
    file.opens();
    h.run_steps(3);
    assert_eq!(rect(&h, "Close"), first);
}
