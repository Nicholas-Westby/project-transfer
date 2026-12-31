//! A look's corners: the boxes, backdrops and rings the app draws itself
//! round its corners as the look's controls do, not as Dark's.

use crate::ui_support::remote::DEPS;
use crate::ui_support::{FakeBackend, NoPicker, build, sample_preview};
use egui::CornerRadius;
use egui::accesskit::Role;
use egui::epaint::Shape;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{CommandRun, OutputLine, RunStatus, TransferState, UiState};
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;
use project_transfer::ui::theme::{Look, visuals};

type H = Harness<'static, App>;

/// A screen: its name, how its state is set and what brings it up.
type Screen = (&'static str, fn(&mut UiState), fn(&mut H));

/// The themes whose controls round their corners otherwise than Dark's.
fn rounded_otherwise() -> Vec<ThemeChoice> {
    let radius = |t: ThemeChoice| visuals::form(Look::of(t, egui::Theme::Dark)).radius;
    let dark = radius(ThemeChoice::Dark);
    let all = ThemeChoice::ALL.into_iter();
    all.filter(|t| *t != ThemeChoice::System && radius(*t) != dark)
        .collect()
}

fn output(s: &mut UiState) {
    let line = OutputLine::new(false, "resolving packages");
    let run = CommandRun {
        id: uuid::Uuid::new_v4(),
        lines: vec![line],
        status: RunStatus::Exited(Some(0)),
        input: None,
        asked_by: None,
        by_program: false,
        waiting: false,
        gated: false,
        sending: None,
        at: None,
        clock: Default::default(),
        state: None,
    };
    s.command_runs.insert(DEPS, run);
}

fn preview(s: &mut UiState) {
    s.transfer = TransferState::Ready(sample_preview(s));
}

/// The screens with a box, backdrop or ring of the app's own, and what
/// brings it up: a command's output, a badge and the keyboard on a link;
/// the pointer on a line of a preview; a project being dragged; Help on
/// the control API; and a command to look over before it runs.
fn screens() -> [Screen; 5] {
    [
        ("main window", output, |h| {
            h.get_by_role_and_label(Role::Button, "Star").focus();
        }),
        ("preview", preview, |h| {
            let line = h.get_all_by_label_contains("README.md").next();
            h.hover_at(line.expect("a line for README.md").rect().center());
        }),
        (
            "a project dragged",
            |_| {},
            |h| {
                let row = h
                    .get_all_by_role_and_label(Role::Button, "tide-tables")
                    .next();
                let row = row.expect("a row for tide-tables").rect();
                h.drag_at(row.center());
                h.run();
                h.hover_at(row.center() + egui::vec2(0.0, 40.0));
            },
        ),
        (
            "Help",
            |_| {},
            |h| {
                h.get_by_role_and_label(Role::Button, "Help").click();
            },
        ),
        (
            "run sheet",
            |_| {},
            |h| {
                h.get_by_label("Run Fetch dependencies").click();
            },
        ),
    ]
}

/// Where a rectangle is drawn with `corners`, in what `shape` holds.
fn drawn_with(shape: &Shape, corners: CornerRadius, found: &mut Vec<egui::Rect>) {
    match shape {
        Shape::Vec(inside) => inside.iter().for_each(|s| drawn_with(s, corners, found)),
        Shape::Rect(r) if r.corner_radius == corners => found.push(r.rect),
        _ => {}
    }
}

#[test]
fn what_the_app_draws_itself_takes_the_looks_corners() {
    let dark = CornerRadius::same(visuals::form(Look::Dark).radius);
    let mut wrong = Vec::new();
    let looks = rounded_otherwise();
    assert!(looks.contains(&ThemeChoice::Cartoon), "{looks:?}");
    for theme in looks {
        for (screen, set, bring_up) in screens() {
            let fake = FakeBackend::seeded();
            fake.update(|s| {
                s.me.theme = theme;
                set(s);
            });
            let mut h = build(fake, Box::new(NoPicker), [1100.0, 900.0], 1.0, false);
            h.run();
            bring_up(&mut h);
            h.run();
            let mut found = Vec::new();
            for clipped in &h.output().shapes {
                drawn_with(&clipped.shape, dark, &mut found);
            }
            for r in found {
                wrong.push(format!("{theme:?}, {screen}: Dark's corners at {r:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
