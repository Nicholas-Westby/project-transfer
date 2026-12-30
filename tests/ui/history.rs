//! A command's runs of this session: what was supplied stays out of sight
//! until asked for, and clearing them asks first.

use super::chains::click;
use crate::ui_support::a11y::focused_name;
use crate::ui_support::remote::{self, DESKTOP, HOOKS, TOKEN};
use crate::ui_support::{FakeBackend, run_files, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, Kept, OutputLine, PREVIEWS, PastFile, PastRun};
use project_transfer::model::groups::Row;
use project_transfer::ui::{App, Backend};

type Window = Harness<'static, App>;

#[test]
fn local_history_hides_inputs_and_requires_confirmation_to_clear_just_one_row() {
    let fake = FakeBackend::seeded();
    fake.update(remote::history);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "History of Install git hooks");
    h.get_by_label("Run history for Install git hooks");
    assert!(h.query_by_label_contains("v2.3.1").is_none());
    h.get_by_label_contains("Show inputs for run 2")
        .click_accesskit();
    h.run_ok();
    h.get_by_label_contains("INPUT_VERSION = v2.3.1");
    h.get_by_label_contains("Hide inputs for run 2")
        .click_accesskit();
    h.run_ok();
    assert!(h.query_by_label_contains("v2.3.1").is_none());
    h.get_by_label_contains("Show inputs for run 2")
        .click_accesskit();
    h.run_ok();
    h.input_mut().focused = false;
    h.run_ok();
    h.input_mut().focused = true;
    h.run_ok();
    assert!(h.query_by_label_contains("v2.3.1").is_none());
    click(&mut h, "Clear history");
    assert!(fake.actions().is_empty());
    click(&mut h, "Clear these runs");
    let p = fake.snapshot().projects[0].id;
    assert_eq!(fake.actions(), [Action::ClearHistory(p, Row::Here(HOOKS))]);
}

/// The sheet covers the page that says whose the command is, and another
/// project can have one of the same name there.
#[test]
fn the_history_of_a_command_there_names_its_project_and_its_computer() {
    for in_list in [false, true] {
        let fake = FakeBackend::seeded();
        fake.update(|s| {
            remote::offered(s, "./token.sh");
            let row = Row::There(DESKTOP, TOKEN);
            let run = PastRun::new(s.projects[0].id, row, "You".into());
            let id = run.id;
            s.history.start(run);
            s.history
                .print(id, &OutputLine::new(false, "tok_4711"), false);
        });
        let mut h = ui_harness(fake);
        let mut row = "History of API token on Desktop Swift Heron";
        if in_list {
            click(&mut h, "2 remote commands");
            row = "History of API token in garden-planner on Desktop Swift Heron";
        }
        click(&mut h, row);
        h.get_by_label("Run history for API token in garden-planner on Desktop Swift Heron");
        h.get_by_label_contains("Show output for run 1")
            .click_accesskit();
        h.run_ok();
        h.get_by_label("Output of API token in garden-planner on Desktop Swift Heron");
    }
}

#[test]
fn the_keyboard_stays_with_the_question_before_a_history_is_cleared() {
    let fake = FakeBackend::seeded();
    fake.update(remote::history);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "History of Install git hooks");
    let focused = |h: &Window, name: &str| {
        let on = h.get_by_label(name).accesskit_node().is_focused();
        assert!(on, "the keyboard is not on {name}");
    };
    // Each of these buttons takes the place of the one pressed.
    h.get_by_label("Clear history").focus();
    h.run_ok();
    h.key_press(egui::Key::Enter);
    h.run_ok();
    focused(&h, "Keep history");
    h.key_press(egui::Key::Enter);
    h.run_ok();
    focused(&h, "Clear history");
    assert!(fake.actions().is_empty());
}

#[test]
fn inputs_shown_when_the_window_was_minimized_are_hidden_once_it_is_back() {
    let fake = FakeBackend::seeded();
    fake.update(remote::history);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "History of Install git hooks");
    h.get_by_label_contains("Show inputs for run 2")
        .click_accesskit();
    h.run_ok();
    h.get_by_label_contains("INPUT_VERSION = v2.3.1");
    // No frame is drawn while the window is minimized: the first one after
    // hears that the keyboard left and that it is back, both at once.
    let events = [false, true].map(egui::Event::WindowFocused);
    h.input_mut().events.extend(events);
    h.run_ok();
    assert!(h.query_by_label_contains("v2.3.1").is_none());
    h.get_by_label_contains("Show inputs for run 2");
    assert!(fake.actions().is_empty());
}

/// Another computer can have a command run again and again. Each of those
/// runs would push the list down from under the pointer.
#[test]
fn newer_runs_wait_until_their_user_asks_for_them() {
    let fake = FakeBackend::seeded();
    fake.update(remote::history);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "History of Install git hooks");
    let inputs = "Show inputs for run 2";
    let before = h.get_by_label_contains(inputs).rect();
    for _ in 0..2 {
        fake.update(|s| {
            let source = "Requested by Laptop Quiet Finch".into();
            let mut run = PastRun::new(s.projects[0].id, Row::Here(HOOKS), source);
            run.parameter("INPUT_VERSION", "v2.3.2");
            s.history.start(run);
        });
        h.run_ok();
    }
    let still = h.get_by_label_contains(inputs).rect();
    assert!(
        (still.min - before.min).length() < 0.1,
        "{still:?} {before:?}"
    );
    assert!(h.query_by_label_contains("inputs for run 4").is_none());
    // The button goes with what it did, and the keyboard on to the newest.
    h.get_by_label("Show 2 newer runs").focus();
    h.run_ok();
    h.key_press(egui::Key::Enter);
    h.run_ok();
    assert!(h.query_by_label_contains("newer run").is_none());
    let newest = focused_name(&h);
    assert!(newest.starts_with("Show inputs for run 4"), "{newest}");
    let after = h.get_by_label_contains(inputs).rect();
    assert!(after.top() > before.top() + 100.0, "{after:?} {before:?}");
}

/// Beside who asked for the run or, where that name is long, under it.
#[test]
fn the_buttons_of_a_run_stay_side_by_side() {
    for name in [
        "Desk",
        "Studio Computer Amber Otter",
        "Managed’s Virtual Machine Swift Wombat",
    ] {
        let fake = FakeBackend::seeded();
        fake.update(|s| {
            for inputs in [1, 0] {
                let source = format!("Requested by {name}");
                let mut run = PastRun::new(s.projects[0].id, Row::Here(HOOKS), source);
                for _ in 0..inputs {
                    run.parameter("INPUT_VERSION", "v2.3.1");
                }
                let id = run.id;
                s.history.start(run);
                let line = OutputLine::new(false, "Fetching hooks");
                s.history.print(id, &line, false);
            }
        });
        let mut h = ui_harness(fake);
        click(&mut h, "History of Install git hooks");
        let middle = |of: &str| h.get_by_label_contains(of).rect().center().y;
        for (left, right) in [
            ("Show inputs for run 1", "Show output for run 1"),
            ("No inputs", "Show output for run 2"),
        ] {
            let off = middle(left) - middle(right);
            assert!(off.abs() < 1.0, "{left} is {off} beside {right}, {name}");
        }
    }
}

/// Each file has a card under the input it was for, and shows in place.
#[test]
fn the_files_of_a_run_show_once_its_inputs_do() {
    let fake = FakeBackend::seeded();
    fake.update(run_files::history);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "History of Install git hooks");
    assert!(h.query_by_label_contains("release-notes.md").is_none());
    let show = |h: &mut Window, name: &str| {
        h.get_by_label_contains(name).click_accesskit();
        h.run_ok();
    };
    show(&mut h, "Show inputs for run 2");
    h.get_by_label("INPUT_VERSION = v1.4.0");
    h.get_by_label("INPUT_NOTES");
    h.get_by_label("ZIP archive, can't be shown here · 48.0 KB");
    // Nothing of a file shows before its user opens it, and there is
    // nothing to open of one that isn't text or a picture.
    assert!(h.query_by_label_contains("# Garden planner 1.4").is_none());
    assert!(h.query_by_label_contains("View plans.zip").is_none());
    show(&mut h, "View release-notes.md");
    h.get_by_label_contains("# Garden planner 1.4");
    let hide = h.get_by_label("Hide release-notes.md for INPUT_NOTES");
    assert_eq!(hide.accesskit_node().data().is_expanded(), Some(true));

    // Another run's inputs take their place, with none of its files open.
    show(&mut h, "Show inputs for run 1");
    assert!(h.query_by_label_contains("login.png").is_none());
    h.get_by_label("Previews were dropped to make room for newer runs.");
    assert!(h.query_by_label_contains("View release-notes.md").is_none());
    show(&mut h, "Show inputs for run 2");
    assert!(h.query_by_label_contains("# Garden planner 1.4").is_none());

    // All of it is hidden while its user is elsewhere.
    show(&mut h, "View release-notes.md");
    h.input_mut().focused = false;
    h.run_ok();
    h.input_mut().focused = true;
    h.run_ok();
    assert!(h.query_by_label_contains("release-notes.md").is_none());
    assert!(fake.actions().is_empty());
}

/// A run can have files and no value, and more files than have a preview.
/// What went with a run can be longer than the sheet: which run it is and
/// what hides them again stay over them.
#[test]
fn inputs_come_into_view_with_their_run_over_them() {
    let fake = FakeBackend::seeded();
    fake.update(run_files::history);
    let mut h = ui_harness(fake);
    h.set_size([760.0, 420.0].into());
    h.run_ok();
    click(&mut h, "History of Install git hooks");
    h.get_by_label_contains("Show inputs for run 2")
        .click_accesskit();
    h.run_ok();
    let title = h
        .get_by_role_and_label(Role::Heading, "Run history for Install git hooks")
        .rect();
    let hide = h.get_by_label_contains("Hide inputs for run 2").rect();
    let ended = h.get_all_by_label("Passed · Exit 0").next().unwrap().rect();
    let close = h.get_by_label("Close").rect();
    assert!(ended.top() > title.bottom(), "{ended:?} {title:?}");
    assert!(ended.bottom() <= hide.top(), "{ended:?} {hide:?}");
    assert!(hide.bottom() + 100.0 < close.top(), "{hide:?} {close:?}");
}

#[test]
fn a_run_with_files_alone_shows_them_too() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let file = |n: usize| {
            let kept = if n < PREVIEWS {
                Kept::Soon
            } else {
                Kept::Nothing
            };
            PastFile::with("INPUT_SHOTS", &format!("shot-{n}.png"), 2_048, kept)
        };
        let run = PastRun::new(s.projects[0].id, Row::Here(HOOKS), "You".into());
        let run = run.with_files((0..PREVIEWS + 2).map(file).collect());
        s.history.start(run);
    });
    let mut h = ui_harness(fake);
    click(&mut h, "History of Install git hooks");
    h.get_by_label_contains("Show inputs for run 1")
        .click_accesskit();
    h.run_ok();
    // The input's name stands over its files once.
    assert_eq!(h.query_all_by_label("INPUT_SHOTS").count(), 1);
    h.get_by_label("View shot-0.png for INPUT_SHOTS");
    assert!(
        h.query_by_label("View shot-12.png for INPUT_SHOTS")
            .is_none()
    );
    h.get_by_label("Only the first 12 files have a preview.");
}

/// A single short text is less to read than another click takes.
#[test]
fn a_short_text_that_went_alone_shows_with_the_inputs() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let dir = tempfile::tempdir().unwrap();
        let script = b"rm -rf ./old\n./publish.sh\n";
        let script = run_files::write(dir.path(), "publish.sh", script);
        let run = PastRun::new(s.projects[0].id, Row::Here(HOOKS), "You".into());
        let run = run.with_files(vec![run_files::past("INPUT_SCRIPT", &script)]);
        s.history.start(run);
    });
    let mut h = ui_harness(fake);
    click(&mut h, "History of Install git hooks");
    h.get_by_label_contains("Show inputs for run 1")
        .click_accesskit();
    h.run_ok();
    h.get_by_label_contains("rm -rf ./old");
    h.get_by_label("Hide publish.sh for INPUT_SCRIPT")
        .click_accesskit();
    h.run_ok();
    assert!(h.query_by_label_contains("rm -rf ./old").is_none());
}
