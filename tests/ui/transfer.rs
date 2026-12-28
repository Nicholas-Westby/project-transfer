//! What the transfer sheet says, over a hand-built state.

use crate::ui_support::{FakeBackend, sample_preview, ui_harness};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Stopped, TransferState};
use project_transfer::net::{NotApproved, Place};
use project_transfer::transfer::{Failure, Summary};
use project_transfer::ui::App;
use std::time::{Duration, Instant};

/// The sheet after a transfer that ended with `summary`. A preview comes
/// first, as in the app, so the sheet knows which request it is reporting on.
fn finished(summary: Summary) -> Harness<'static, App> {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    let mut h = ui_harness(fake.clone());
    fake.update(|s| s.transfer = TransferState::Finished(summary));
    h.run();
    h
}

#[test]
fn a_finished_transfer_reads_its_time_in_minutes_and_its_speed() {
    let h = finished(Summary {
        files: 25_731,
        bytes: 9_973_000_000,
        took_ms: 2_409_300,
        ..Default::default()
    });
    h.get_by_label_contains("in 40 min 9 s.");
    h.get_by_label("10.0 GB sent at 4.1 MB/s.");
}

#[test]
fn a_finished_transfer_says_what_it_left_unticked() {
    let h = finished(Summary {
        files: 3,
        unticked: 2,
        took_ms: 1_000,
        ..Default::default()
    });
    h.get_by_label("Left 2 unticked files as they were.");
}

#[test]
fn a_transfer_too_small_to_measure_gives_no_speed() {
    let h = finished(Summary {
        files: 1,
        bytes: 14,
        took_ms: 75_000,
        ..Default::default()
    });
    h.get_by_label_contains("in 1 min 15 s.");
    h.get_by_label("14 bytes sent.");
}

#[test]
fn a_transfer_of_folders_alone_says_that_they_went() {
    let h = finished(Summary {
        folders: 2,
        took_ms: 20,
        ..Default::default()
    });
    h.get_by_label("Pushed 2 folders to Desktop Swift Heron in under 0.1 s.");
    assert!(h.query_by_label_contains("bytes sent").is_none());
}

#[test]
fn a_running_transfer_shows_elapsed_and_remaining_time() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    // Set after the harness is built, so little of the real clock runs before
    // the sheet is read.
    fake.update(|s| {
        s.transfer = TransferState::Running {
            done: 5_400_000_000,
            total: 10_000_000_000,
            files: 25_731,
            current: "src/a.txt".into(),
            // A Windows clock counts from boot, so it may not reach back that far.
            started: Instant::now()
                .checked_sub(Duration::from_secs(754))
                .unwrap_or_else(Instant::now),
            left: Some(Duration::from_secs(1_500)),
        }
    });
    h.run();
    // The seconds are the real clock's, so they may have moved on by now.
    let line = h.get_by_label_contains("elapsed, about 25 min left");
    // A label keeps its text in the node's value, not its label.
    let text = line.accesskit_node().value().unwrap_or_default();
    assert!(text.starts_with("12 min "), "{text}");
}

#[test]
fn the_sheet_names_folders_it_leaves_out() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    let h = ui_harness(fake);
    h.get_by_label("Left out.");
    h.get_by_label_contains("pushing it would empty the copy");
}

/// The sheet after a transfer, or the comparison before it, stopped with
/// `why`, which happened at `place`.
fn failed(why: &str, place: Option<Place>, writing: bool) -> Harness<'static, App> {
    stopped(Stopped {
        why: why.into(),
        place,
        writing,
        unapproved: None,
    })
}

fn stopped(how: Stopped) -> Harness<'static, App> {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    let mut h = ui_harness(fake.clone());
    fake.update(|s| s.transfer = TransferState::Failed(how));
    h.run();
    h
}

#[test]
fn a_comparison_that_stopped_says_which_computer_to_fix() {
    let why = "Could not read /home/sam/dev/app: Permission denied (os error 13)";
    let h = failed(why, Some(Place::Peer), false);
    h.get_by_label("Could not compare the folders");
    h.get_by_label(why);
    h.get_by_label("This happened on Desktop Swift Heron.");
    h.get_by_label("Nothing was copied. Fix it on Desktop Swift Heron, then try again.");

    let h = failed(why, Some(Place::Here), false);
    h.get_by_label("This happened on this computer.");
    h.get_by_label("Nothing was copied. Fix it on this computer, then try again.");
}

/// Nothing went wrong on either computer, so there is nothing to fix.
#[test]
fn a_request_that_was_not_approved_says_who_said_so() {
    for (how, said) in [
        (
            NotApproved::Denied,
            "Someone on Desktop Swift Heron denied the request.",
        ),
        (
            NotApproved::Unanswered,
            "Nobody on Desktop Swift Heron answered the request in time. Ask again when someone \
             is there.",
        ),
    ] {
        let h = stopped(Stopped::of(&how.into(), false));
        h.get_by_label("The request wasn't approved");
        h.get_by_label(said);
        h.get_by_label("Nothing was copied.");
        for other in ["This happened", "Fix it", "The host"] {
            assert!(h.query_by_label_contains(other).is_none(), "{other}");
        }
    }
}

#[test]
fn a_transfer_cut_off_says_so_and_what_stays() {
    let h = failed("unexpected end of file", Some(Place::Connection), true);
    h.get_by_label("The transfer stopped");
    h.get_by_label("This happened in the connection to Desktop Swift Heron.");
    h.get_by_label(
        "Files already copied stay in place. Try again when Desktop Swift Heron is reachable.",
    );
    // An error that says what to do is left to say it.
    let h = failed(
        "\"a.txt\" changed while it was being sent. Try again.",
        Some(Place::Here),
        true,
    );
    h.get_by_label("Files already copied stay in place.");
    // A cancel happened nowhere.
    let h = failed("The transfer was cancelled.", None, true);
    assert!(h.query_by_label_contains("This happened").is_none());
}

#[test]
fn files_that_could_not_be_written_are_listed_by_computer() {
    let fail = |rel: &str, place| Failure {
        folder: "app".into(),
        rel: rel.into(),
        why: "The file is in use.".into(),
        place,
        part_gone: false,
    };
    let h = finished(Summary {
        files: 3,
        took_ms: 1_000,
        failures: vec![
            fail("a.db", Place::Peer),
            fail("b.db", Place::Here),
            fail("c.db", Place::Peer),
        ],
        ..Default::default()
    });
    h.get_by_label("1 file could not be written on this computer:");
    h.get_by_label("2 files could not be written on Desktop Swift Heron:");
}
