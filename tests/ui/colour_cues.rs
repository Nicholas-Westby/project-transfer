//! States told by more than colour: a warning or an error in words, a line a
//! command wrote as an error marked, the chosen one of a row of choices and
//! the shown project marked on screen.

use crate::ui_support::parts::grab_near;
use crate::ui_support::pixels::each_look;
use crate::ui_support::remote::DEPS;
use crate::ui_support::{FakeBackend, NoPicker, build, ui_harness};
use egui::Rect;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{
    ActivityKind, ActivityLine, CommandRun, OutputLine, RunStatus, UiState,
};
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;
use std::sync::Arc;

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

/// The core marks names with backticks, which stand for a typeface.
#[test]
fn a_name_in_the_activity_shows_without_its_backticks() {
    let fake = FakeBackend::seeded();
    let text = "Saved command `Start`.";
    fake.update(|s| s.activity.push(line(text, ActivityKind::Info)));
    let mut h = ui_harness(fake);
    h.get_by_label("Saved command Start.");
    h.state_mut().view.activity_open = true;
    h.run();
    h.get_by_label_contains(": Saved command Start.");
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
    let pix = grab_near(h, r.expand(1.0));
    pix.standing_out(edge(r), 2.0, pix.commonest(r, 2.0))
}

/// A window over the seed with `more`, to show in each look (`each_look`)
/// and draw in part (`grab_near`): only what a check reads.
fn drawn(more: impl FnOnce(&mut UiState)) -> (Arc<FakeBackend>, H) {
    let fake = FakeBackend::seeded();
    fake.update(more);
    let mut h = build(
        fake.clone(),
        Box::new(NoPicker),
        [1100.0, 1040.0],
        2.0,
        true,
    );
    h.run_ok();
    (fake, h)
}

/// How many pixels in the left margin of the theme card `name` stand out
/// 3:1 from the sheet just left of it. Only the mark of the chosen card
/// is drawn there, 4.5 to 6.5 points in from the edge of its place: the
/// card draws its own edge and its theme's colours from 8 points in.
fn card_marked(h: &mut H, name: &str) -> usize {
    h.get_by_role_and_label(Role::RadioButton, name)
        .scroll_to_me();
    h.run_ok();
    let r = h.get_by_role_and_label(Role::RadioButton, name).rect();
    let near = Rect::from_min_max(
        r.min - egui::vec2(5.0, 1.0),
        r.left_bottom() + egui::vec2(8.0, 1.0),
    );
    let pix = grab_near(h, near);
    let beside = Rect::from_min_max(
        egui::pos2(r.left() - 4.0, r.top()),
        egui::pos2(r.left() - 1.0, r.bottom()),
    );
    let margin = Rect::from_min_max(r.min, egui::pos2(r.left() + 7.0, r.bottom()));
    pix.standing_out(
        margin.shrink2(egui::vec2(0.0, 3.0)),
        2.0,
        pix.commonest(beside, 2.0),
    )
}

#[test]
fn the_chosen_theme_is_marked_by_more_than_its_fill() {
    let (fake, mut h) = drawn(|_| {});
    h.get_by_label("Settings").click_accesskit();
    h.run_ok();
    each_look(&fake, &mut h, |tag, theme, h| {
        let other = match theme {
            ThemeChoice::Dark => "Light",
            _ => "Dark",
        };
        assert!(
            card_marked(h, theme.name()) >= 10,
            "{tag}: the chosen one has no mark"
        );
        assert_eq!(card_marked(h, other), 0, "{tag}: one not chosen is marked");
    });
}

#[test]
fn the_shown_project_is_marked_by_more_than_its_tint() {
    let (fake, mut h) = drawn(|_| {});
    each_look(&fake, &mut h, |tag, _, h| {
        assert!(
            marked(h, "garden-planner") >= 10,
            "{tag}: the shown row has no mark"
        );
        assert_eq!(marked(h, "tide-tables"), 0, "{tag}: another row is marked");
    });
}

#[test]
fn a_line_a_command_wrote_as_an_error_is_marked_and_said() {
    let out = OutputLine::new;
    let run = |s: &mut UiState| {
        let run = CommandRun {
            id: uuid::Uuid::new_v4(),
            lines: vec![
                out(false, "resolving packages"),
                out(true, "warning: lockfile is old"),
            ],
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
    };
    let (fake, mut h) = drawn(run);
    each_look(&fake, &mut h, |tag, _, h| {
        let said = "Error output: warning: lockfile is old";
        h.get_by_label(said);
        let err = h.get_by_label(said).rect();
        let ok = h.get_by_label("resolving packages").rect();
        let pix = grab_near(h, err.union(ok).expand(9.0));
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
    });
}
