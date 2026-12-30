//! What a command's runs printed, in its history: out of sight until asked
//! for, then in a sheet of its own, marked and copied as in the output
//! panel.

use super::chains::click;
use crate::ui_support::a11y::{focus_in_dialog, focused_name};
use crate::ui_support::remote::{self, HOOKS};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build, ui_harness};
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Approval, Outcome, OutputLine, PastRun, UiState};
use project_transfer::model::groups::Row;
use project_transfer::ui::App;
use std::sync::Arc;

pub(super) type Window = Harness<'static, App>;

const LIST: &str = "Run history for Install git hooks";
const SHEET: &str = "Output of Install git hooks";
const FIRST: &str = "Fetching hooks v2.3.1";
const LAST: &str = "All hooks are in place.";

pub(super) fn opened(fake: &Arc<FakeBackend>) -> Window {
    let mut h = ui_harness(fake.clone());
    click(&mut h, "History of Install git hooks");
    h
}

/// The history of the seed's two runs.
pub(super) fn seeded() -> (Arc<FakeBackend>, Window) {
    let fake = FakeBackend::seeded();
    fake.update(remote::history);
    let h = opened(&fake);
    (fake, h)
}

pub(super) fn press(h: &mut Window, start: &str) {
    h.get_by_label_contains(start).click_accesskit();
    h.run_ok();
}

fn shows(h: &Window, text: &str) -> bool {
    h.query_by_label(text).is_some()
}

/// One run that goes on, which is in the history alone.
pub(super) fn going(s: &mut UiState) -> uuid::Uuid {
    let run = PastRun::new(s.projects[0].id, Row::Here(HOOKS), "You".into());
    let id = run.id;
    s.history.start(run);
    id
}

pub(super) fn print(s: &mut UiState, run: uuid::Uuid, text: &str) {
    s.history.print(run, &OutputLine::new(false, text), false);
}

#[test]
fn output_shows_only_when_asked_for_and_in_a_sheet_of_its_own() {
    let (_, mut h) = seeded();
    assert!(!shows(&h, LAST) && !shows(&h, "Fetching hooks v2.3.0"));
    press(&mut h, "Show output for run 2");
    assert!(shows(&h, SHEET) && !shows(&h, LIST));
    assert!(shows(&h, LAST) && !shows(&h, "Fetching hooks v2.3.0"));
    // Which run it is, as the history says it.
    h.get_by_label("Passed · Exit 0");
    h.get_by_label("Requested by Desktop Swift Heron");
    click(&mut h, "Back to history");
    assert!(shows(&h, LIST) && !shows(&h, LAST));

    // The other one's, with its error marked in words too.
    press(&mut h, "Show output for run 1");
    assert!(shows(&h, "Fetching hooks v2.3.0") && !shows(&h, LAST));
    h.get_by_label("Error output: error: there is no v2.3.0");
    // Escape goes back as well, and no further.
    h.key_press(Key::Escape);
    h.run_ok();
    assert!(shows(&h, LIST) && !shows(&h, "Fetching hooks v2.3.0"));
}

/// The arrows move the output as soon as it shows, and the history has the
/// keyboard back where it was.
#[test]
fn the_keyboard_goes_into_the_output_and_back_to_its_button() {
    let fake = FakeBackend::seeded();
    fake.update(remote::history);
    // At the app's usual size there is more of it than shows.
    let mut h = build(fake, Box::new(NoPicker), SIZE, 1.0, false);
    click(&mut h, "History of Install git hooks");
    let focused = |h: &Window, name: &str| {
        let on = h.get_by_label_contains(name).accesskit_node().is_focused();
        assert!(on, "the keyboard is not on {name}");
    };
    h.get_by_label_contains("Show output for run 2").focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    focused(&h, "Output of run 2");
    let part = h.get_by_label_contains("Output of run 2").rect();
    let first = |h: &Window| h.get_by_label(FIRST).rect();
    assert!(!part.contains_rect(first(&h)));
    h.key_press(Key::Home);
    h.run_ok();
    assert!(part.contains_rect(first(&h)));
    h.key_press(Key::Escape);
    h.run_ok();
    focused(&h, "Show output for run 2");
    // It opens at its end again, wherever it was scrolled to.
    h.key_press(Key::Enter);
    h.run_ok();
    assert!(part.contains_rect(h.get_by_label(LAST).rect()));
}

#[test]
fn both_outputs_are_copied_as_they_came() {
    let (_, mut h) = seeded();
    press(&mut h, "Show output for run 1");
    h.get_by_label("Copy output").click_accesskit();
    let mut copied = None;
    for _ in 0..6 {
        h.step();
        for c in &h.output().platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = c {
                copied = Some(text.clone());
            }
        }
    }
    let both = "Fetching hooks v2.3.0\nerror: there is no v2.3.0";
    assert_eq!(copied.as_deref(), Some(both));
    // It says so, until the sheet closes.
    assert!(shows(&h, "Copied."));
    click(&mut h, "Back to history");
    press(&mut h, "Show output for run 1");
    assert!(!shows(&h, "Copied."));
}

#[test]
fn a_run_still_going_shows_more_as_it_prints() {
    let fake = FakeBackend::seeded();
    let mut run = None;
    fake.update(|s| run = Some(going(s)));
    let run = run.unwrap();
    let mut h = opened(&fake);
    // Nothing yet, which is not to say that it printed nothing.
    assert!(h.query_by_label_contains("Show output").is_none());
    assert!(!shows(&h, "No output"));
    fake.update(|s| print(s, run, "Fetching hooks"));
    h.run_ok();
    press(&mut h, "Show output for run 1");
    assert!(shows(&h, "Fetching hooks"));
    // The sheet grows with it, and stays at the end of it.
    for n in 1..=100 {
        fake.update(|s| print(s, run, &format!("Installed hook {n}")));
        h.run_ok();
    }
    let part = h.get_by_label_contains("Output of run 1").rect();
    let last = h.get_by_label("Installed hook 100").rect();
    assert!(part.contains_rect(last), "{last:?} in {part:?}");
    assert!(part.height() > 0.55 * h.ctx.content_rect().height());
    // Its end shows here as well.
    h.get_by_label("Running");
    fake.update(|s| s.history.finish(run, Outcome::Exited(0)));
    h.run_ok();
    h.get_by_label("Passed · Exit 0");
}

#[test]
fn a_run_says_that_it_printed_nothing_or_that_some_of_it_is_gone() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let quiet = going(s);
        s.history.finish(quiet, Outcome::Exited(0));
    });
    let mut h = opened(&fake);
    assert!(shows(&h, "No output"));
    assert!(h.query_by_label_contains("Show output").is_none());

    // The end of a long output is kept.
    let cut = "The start of this output exceeded the history limit and was dropped.";
    fake.update(|s| {
        let run = going(s);
        for n in 0..=project_transfer::core::OUTPUT_CAP {
            print(s, run, &format!("line {n}"));
        }
        s.history.finish(run, Outcome::Exited(0));
    });
    h.run_ok();
    assert!(!shows(&h, cut));
    press(&mut h, "Show 1 newer run");
    press(&mut h, "Show output for run 2");
    assert!(shows(&h, cut) && shows(&h, "line 2000") && !shows(&h, "line 0"));

    // And none of an old run's, once newer ones need the room.
    let dropped = |h: &Window| {
        let said = "Its output was dropped to make room for newer runs.";
        h.query_all_by_label(said).count()
    };
    assert_eq!(dropped(&h), 0);
    fake.update(|s| {
        let text = "x".repeat(60_000);
        for _ in 0..18 {
            let run = going(s);
            for _ in 0..17 {
                print(s, run, &text);
            }
            s.history.finish(run, Outcome::Exited(0));
        }
    });
    h.run_ok();
    // That one's own went while it showed: the history says so.
    assert!(shows(&h, LIST) && !shows(&h, "line 2000"));
    assert!(dropped(&h) > 0);
}

/// Whoever goes to an editor to put right what failed reads on here. What
/// the run was given hides all the same.
#[test]
fn output_stays_open_when_the_window_leaves_the_front() {
    let (_, mut h) = seeded();
    press(&mut h, "Show inputs for run 2");
    press(&mut h, "Show output for run 2");
    h.input_mut().focused = false;
    h.run_ok();
    assert!(shows(&h, LAST) && !shows(&h, LIST));
    h.input_mut().focused = true;
    h.run_ok();
    assert!(shows(&h, LAST) && !shows(&h, LIST));
    // Minimized, it draws nothing until it is back.
    let events = [false, true].map(egui::Event::WindowFocused);
    h.input_mut().events.extend(events);
    h.run_ok();
    assert!(shows(&h, LAST));
    click(&mut h, "Back to history");
    h.get_by_label_contains("Show inputs for run 2");
}

/// It covers what is being read, and once it is answered that is there
/// again, where it was, and so is the keyboard.
#[test]
fn a_request_for_approval_leaves_the_output_open_under_it() {
    let fake = FakeBackend::seeded();
    fake.update(remote::history);
    let mut h = build(fake.clone(), Box::new(NoPicker), SIZE, 1.0, false);
    click(&mut h, "History of Install git hooks");
    h.get_by_label_contains("Show output for run 2").focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    h.key_press(Key::Home);
    h.run_ok();
    let place = h.get_by_label(FIRST).rect();
    let comes = |h: &mut Window| {
        fake.update(|s| {
            let p = &s.projects[0];
            let ask = Approval::new(s.peers[0].peer.id, "Laptop", p, &p.commands[0]);
            s.approvals.push(ask.into());
        });
        h.run_ok();
        assert!(focus_in_dialog(h, "Approve remote request?"));
    };
    let answered = |h: &mut Window| {
        fake.update(|s| s.approvals.clear());
        h.run_ok();
    };
    // The window can be in the background as it comes, and brought back for
    // it.
    for away in [false, true] {
        if away {
            let events = [false, true].map(egui::Event::WindowFocused);
            h.input_mut().events.extend(events);
        }
        comes(&mut h);
        answered(&mut h);
        assert_eq!(h.get_by_label(FIRST).rect(), place);
        assert!(focused_name(&h).starts_with("Output of run 2"));
    }
}
