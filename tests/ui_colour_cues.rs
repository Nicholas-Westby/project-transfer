//! States told by more than colour: a warning or an error in words, a line a
//! command wrote as an error marked, the chosen one of a row of choices and
//! the shown project marked on screen.

mod ui_support;

use egui::Rect;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{
    ActivityKind, ActivityLine, CommandRun, OutputLine, RunStatus, UiState,
};
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;
use ui_support::pixels::{THEMES, grab};
use ui_support::remote::DEPS;
use ui_support::{FakeBackend, NoPicker, SIZE, build, ui_harness};

type H = Harness<'static, App>;

fn line(text: &str, kind: ActivityKind) -> ActivityLine {
    ActivityLine {
        at_ms: project_transfer::transfer::projects::now_ms(),
        text: text.into(),
        kind,
    }
}

#[test]
fn a_warning_and_an_error_in_the_activity_say_what_they_are() {
    for (kind, word) in [
        (ActivityKind::Warn, "Warning: "),
        (ActivityKind::Error, "Error: "),
    ] {
        let fake = FakeBackend::seeded();
        fake.update(|s| {
            s.activity
                .push(line("Desktop Swift Heron went offline.", kind))
        });
        let h = ui_harness(fake);
        h.get_by_label(&format!("{word}Desktop Swift Heron went offline."));
    }
}

/// The left edge of `r`, where no text is: a mark drawn there is the only
/// thing that can stand out.
fn edge(r: Rect) -> Rect {
    Rect::from_min_max(r.min, egui::pos2(r.left() + 3.0, r.bottom())).shrink2(egui::vec2(0.0, 3.0))
}

/// How many pixels at the left edge of the node `label` stand out 3:1 from
/// what most of the node is drawn on.
fn marked(h: &mut H, label: &str) -> usize {
    let r = h.get_by_role_and_label(Role::Button, label).rect();
    let pix = grab(h);
    pix.standing_out(edge(r), 2.0, pix.commonest(r, 2.0))
}

fn drawn(theme: ThemeChoice, more: impl FnOnce(&mut UiState)) -> H {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.me.theme = theme;
        more(s);
    });
    let mut h = build(fake, Box::new(NoPicker), [1100.0, 1040.0], 2.0, true);
    h.run_ok();
    h
}

#[test]
fn the_chosen_theme_is_marked_by_more_than_its_fill() {
    for (tag, theme) in THEMES {
        let mut h = drawn(theme, |_| {});
        h.get_by_label("Settings").click_accesskit();
        h.run_ok();
        let (chosen, other) = match theme {
            ThemeChoice::Light => ("Light", "Dark"),
            _ => ("Dark", "Light"),
        };
        assert!(
            marked(&mut h, chosen) >= 10,
            "{tag}: the chosen one has no mark"
        );
        assert_eq!(marked(&mut h, other), 0, "{tag}: one not chosen is marked");
    }
}

#[test]
fn the_shown_project_is_marked_by_more_than_its_tint() {
    for (tag, theme) in THEMES {
        let mut h = drawn(theme, |_| {});
        assert!(
            marked(&mut h, "garden-planner") >= 10,
            "{tag}: the shown row has no mark"
        );
        assert_eq!(
            marked(&mut h, "tide-tables"),
            0,
            "{tag}: another row is marked"
        );
    }
}

#[test]
fn a_line_a_command_wrote_as_an_error_is_marked_and_said() {
    let out = |stderr: bool, text: &str| OutputLine {
        stderr,
        text: text.into(),
    };
    let run = |s: &mut UiState| {
        let run = CommandRun {
            lines: vec![
                out(false, "resolving packages"),
                out(true, "warning: lockfile is old"),
            ],
            status: RunStatus::Exited(Some(0)),
            asked_by: None,
            waiting: false,
            sending: None,
        };
        s.command_runs.insert(DEPS, run);
    };
    for (tag, theme) in THEMES {
        let mut h = drawn(theme, run);
        let said = "Error output: warning: lockfile is old";
        h.get_by_label(said);
        let err = h.get_by_label(said).rect();
        let ok = h.get_by_label("resolving packages").rect();
        let pix = grab(&mut h);
        let gutter = |r: Rect| {
            Rect::from_min_max(
                egui::pos2(r.left() - 8.0, r.top()),
                egui::pos2(r.left() - 2.0, r.bottom()),
            )
        };
        let ground = pix.commonest(ok.expand(4.0), 2.0);
        assert!(
            pix.standing_out(gutter(err), 2.0, ground) >= 10,
            "{tag}: no mark"
        );
        assert_eq!(
            pix.standing_out(gutter(ok), 2.0, ground),
            0,
            "{tag}: a mark on output"
        );
    }
    let _ = SIZE;
}
