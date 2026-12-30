//! The project has three folders above its commands. At the default
//! window size there isn't room to see a run without moving the page.

use crate::ui_support::chains::{RELEASE, with_plain};
use crate::ui_support::remote::{self, DESKTOP, HOOKS};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build};
use egui::accesskit::Role;
use egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{CommandRun, OutputLine, RunStatus};
use project_transfer::ui::App;
use std::sync::Arc;

type Window = Harness<'static, App>;
const BUTTON: &str = "Run Install git hooks";

fn window(fake: &Arc<FakeBackend>) -> Window {
    fake.update(|s| s.command_runs.clear());
    build(fake.clone(), Box::new(NoPicker), SIZE, 1.0, false)
}

fn click(h: &mut Window, label: &str) {
    h.get_by_role_and_label(Role::Button, label)
        .click_accesskit();
    h.run_ok();
}

fn visible(h: &Window, button: &str, status: &str) {
    let row = h.get_by_label(button).rect();
    let end = h.get_by_label(status).rect();
    let strip = h.get_by_role_and_label(Role::Button, "Activity").rect();
    assert!(
        row.top() > 50.0 && row.bottom() <= end.top() && end.bottom() < strip.top() - 8.0,
        "{row:?} through {end:?} should show above {strip:?}"
    );
}

fn lines(n: usize) -> Vec<Arc<OutputLine>> {
    (0..n)
        .map(|i| OutputLine::new(false, format!("line {i}")))
        .collect()
}

#[test]
fn the_status_stays_in_sight_as_output_grows_and_the_run_finishes() {
    let fake = FakeBackend::seeded();
    let mut h = window(&fake);
    click(&mut h, BUTTON);
    fake.update(|s| {
        s.command_runs.insert(HOOKS, CommandRun::started(None));
    });
    h.run_ok();
    visible(&h, BUTTON, "Running…");
    fake.update(|s| s.command_runs.get_mut(&HOOKS).unwrap().lines = lines(24));
    h.run_ok();
    visible(&h, BUTTON, "Running…");
    fake.update(|s| s.command_runs.get_mut(&HOOKS).unwrap().status = RunStatus::Exited(Some(0)));
    h.run_ok();
    visible(&h, BUTTON, "Finished with exit code 0");
}

#[test]
fn chains_and_commands_asked_of_a_peer_bring_their_own_output_into_view() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        with_plain(s);
        remote::offered(s, "./token");
    });
    let mut h = window(&fake);
    let chain = "Run Prepare workspace";
    click(&mut h, chain);
    click(&mut h, "Run chain");
    fake.update(|s| {
        let mut run = CommandRun::started(None);
        run.at = Some("Waiting to try again".into());
        run.lines = lines(24);
        s.command_runs.insert(RELEASE, run);
    });
    h.run_ok();
    visible(&h, chain, "Waiting to try again…");
    click(&mut h, "Run API token");
    fake.update(|s| {
        let mut run = CommandRun::asked();
        run.lines = lines(24);
        run.status = RunStatus::Exited(Some(0));
        s.remote_runs
            .insert((DESKTOP, s.projects[0].id, remote::TOKEN), run);
    });
    h.run_ok();
    visible(&h, "Run API token", "Finished with exit code 0");
}

#[test]
fn scrolling_away_while_a_command_runs_stops_following_it() {
    let fake = FakeBackend::seeded();
    let mut h = window(&fake);
    click(&mut h, BUTTON);
    fake.update(|s| {
        s.command_runs.insert(HOOKS, CommandRun::started(None));
    });
    h.run_ok();
    let showing = h.get_by_label(BUTTON).rect();
    h.hover_at(showing.center());
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, -120.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    h.run_ok();
    let away = h.get_by_label(BUTTON).rect().top();
    assert!(away < showing.top());
    fake.update(|s| s.command_runs.get_mut(&HOOKS).unwrap().lines = lines(24));
    h.run_ok();
    assert_eq!(h.get_by_label(BUTTON).rect().top(), away);
}

/// Nothing else has the window drawn again while a command is quiet.
#[test]
fn a_line_shows_as_soon_as_it_is_printed() {
    let fake = FakeBackend::seeded();
    let mut h = window(&fake);
    click(&mut h, BUTTON);
    let mut run = CommandRun::started(None);
    run.status = RunStatus::Exited(Some(0));
    fake.update(|s| {
        s.command_runs.insert(HOOKS, run);
    });
    for n in 1..=30 {
        fake.update(|s| s.command_runs.get_mut(&HOOKS).unwrap().lines = lines(n));
        assert!(h.run_ok().is_some(), "{n} lines are drawn again for ever");
    }
    let part = h.get_by_label("Output of Install git hooks").rect();
    let last = h.get_by_label("line 29").rect();
    assert!(part.contains_rect(last), "{last:?} in {part:?}");
}

/// A third of the window, wherever the row is: far down the page it had
/// room for three lines, and in a tall window no more than in a low one.
#[test]
fn every_commands_output_gets_the_same_share_of_the_window() {
    for (size, tall) in [(SIZE, 240.0), ([1100.0, 1440.0], 480.0)] {
        let fake = FakeBackend::seeded();
        fake.update(|s| {
            for c in &s.projects[0].commands {
                let mut run = CommandRun::started(None);
                (run.lines, run.status) = (lines(300), RunStatus::Exited(Some(0)));
                s.command_runs.insert(c.id, run);
            }
        });
        let mut h = build(fake, Box::new(NoPicker), size, 1.0, false);
        for label in ["Install git hooks", "Fetch dependencies"] {
            // Its size is that of what shows of it.
            h.get_by_label(&format!("Copy output of {label}"))
                .scroll_to_me();
            h.run_ok();
            let part = h.get_by_label(&format!("Output of {label}")).rect();
            assert!(
                (part.height() - tall).abs() < 1.0,
                "{label} at {size:?}: {} for {tall}",
                part.height()
            );
        }
    }
}

#[test]
fn a_run_for_someone_else_does_not_move_the_page() {
    let fake = FakeBackend::seeded();
    let mut h = window(&fake);
    let before = h.get_by_label(BUTTON).rect();
    fake.update(|s| {
        let mut run = CommandRun::started(Some("Laptop".into()));
        run.lines = lines(24);
        s.command_runs.insert(HOOKS, run);
    });
    h.run_ok();
    assert_eq!(h.get_by_label(BUTTON).rect().top(), before.top());
}

#[test]
fn replies_are_hidden_and_cleared_after_send() {
    use std::sync::mpsc;
    struct Echo(mpsc::Sender<Vec<u8>>);
    impl std::io::Write for Echo {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.send(bytes.to_vec()).unwrap();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let fake = FakeBackend::seeded();
    let (tx, rx) = mpsc::channel();
    fake.update(|s| {
        s.command_runs.get_mut(&HOOKS).unwrap().input =
            Some(project_transfer::commands::Replies::new(Echo(tx)));
    });
    let mut h = crate::ui_support::ui_harness(fake.clone());
    let label = "Command input for Install git hooks";
    h.get_by_label(label).focus();
    h.run_ok();
    h.get_by_label(label).type_text("a private reply");
    h.run_ok();
    assert!(
        !h.get_by_label(label)
            .accesskit_node()
            .value()
            .unwrap_or_default()
            .contains("private")
    );
    h.key_press(egui::Key::Enter);
    h.run_ok();
    let mut received = vec![];
    while !received.ends_with(b"\n") {
        received.extend(rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap());
    }
    assert_eq!(received, b"a private reply\n");
    assert!(
        h.get_by_label(label)
            .accesskit_node()
            .value()
            .unwrap_or_default()
            .is_empty()
    );
    assert!(fake.actions().is_empty());
}

/// Another computer that runs it again and again opens and shuts nothing.
#[test]
fn an_output_stays_as_its_user_left_it_whoever_runs_the_command_next() {
    let fake = FakeBackend::seeded();
    let mut h = window(&fake);
    let finish = |h: &mut Window| {
        fake.update(|s| {
            let mut run = CommandRun::started(Some("Laptop".into()));
            run.lines = lines(24);
            run.status = RunStatus::Exited(Some(0));
            s.command_runs.insert(HOOKS, run);
        });
        h.run_ok();
    };
    let shows = |h: &Window| h.query_by_label("line 23").is_some();
    let words = "Finished for Laptop. Output of Install git hooks";
    finish(&mut h);
    assert!(!shows(&h));
    click(&mut h, words);
    assert!(shows(&h));
    finish(&mut h);
    assert!(shows(&h));
    click(&mut h, "Hide output of Install git hooks");
    assert!(!shows(&h));
    finish(&mut h);
    assert!(!shows(&h));
    // This window's user wants to see what they start.
    click(&mut h, BUTTON);
    fake.update(|s| {
        s.command_runs.insert(HOOKS, CommandRun::started(None));
        s.command_runs.get_mut(&HOOKS).unwrap().lines = lines(24);
    });
    h.run_ok();
    assert!(shows(&h));
    finish(&mut h);
    assert!(shows(&h));
}
