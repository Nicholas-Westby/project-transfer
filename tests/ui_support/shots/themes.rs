//! Each theme on the screens that show most of it: the main window with a
//! project shown, groups in groups, a transfer preview, Settings at the
//! theme picker, a sheet with fields, boxes to tick and a filled button,
//! and a tour. At 1x and 2x for every theme, and at 1.5x as well for the
//! ones that draw; their main
//! window also at 1.25x and 3x, and at 1x with larger text.
//! `UI_SHOTS_ONLY=t-` renders only these.

use super::super::{nested, pixels::themes, sample_preview, tours};
use super::{FakeBackend, finish, linting, skipped, window_at};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{TransferState, UiState};
use project_transfer::model::groups::Fold;
use project_transfer::model::project_groups::GroupEdit;
use project_transfer::model::{TextSize, ThemeChoice};
use project_transfer::ui::App;
use project_transfer::ui::theme::Look;
use std::path::Path;

/// Whether `theme` draws, and so is shown at more densities: where thin
/// lines and patterns meet whole pixels differently.
fn showy(theme: ThemeChoice) -> bool {
    Look::of(theme, egui::Theme::Dark).draws()
}

/// Where a screen is drawn: pixels per point, the end of its name and the
/// text size in percent.
type At = (f32, &'static str, u16);

/// Both a standard and a Retina capture for every theme in the gallery.
const ALL_AT: [At; 2] = [(1.0, "1x", 100), (2.0, "2x", 100)];

/// Its main window besides: Windows at 125 percent, Retina at 3x, and 1x
/// with the text at 150 and 200 percent, which the drawing meets as a
/// density of its own.
const MAIN_AT: [At; 4] = [
    (1.25, "1.25x", 100),
    (3.0, "3x", 100),
    (1.0, "text150", 150),
    (1.0, "text200", 200),
];

/// A screen: its name, how the state is set, and what opens it.
type Screen = (
    &'static str,
    fn(&mut UiState),
    fn(&mut Harness<'static, App>),
);

fn preview(s: &mut UiState) {
    s.transfer = TransferState::Ready(sample_preview(s));
}

/// Groups in groups, open and folded, of projects and of commands.
fn groups(s: &mut UiState) {
    nested::nested(s);
    let order = s.me.command_order.values_mut().next();
    order
        .expect("the groups")
        .fold(&Fold::Group("Build > Release".into()), true);
    nested::project_groups(s);
    let tools = GroupEdit::Fold(nested::group(4), true);
    s.me.project_groups.apply(tools).unwrap();
}

fn settings(h: &mut Harness<'static, App>) {
    h.get_by_label("Settings").click_accesskit();
    h.run_ok();
    h.get_by_role_and_label(Role::RadioGroup, "Theme")
        .scroll_to_me();
}

fn sheet(h: &mut Harness<'static, App>) {
    h.get_by_label("Add command").click_accesskit();
}

fn tour(h: &mut Harness<'static, App>) {
    tours::start(h, "Transfers");
    h.run_steps(8);
}

pub fn all(dir: &Path) {
    // Their trees are those of the screens 01, 04, 13, 16 and the tour's but
    // for the chosen card, which the picker's own tests check.
    if linting() {
        return;
    }
    let screens: [Screen; 6] = [
        ("main", |_| {}, |_| {}),
        ("groups", groups, |h| {
            h.get_by_label("Search commands").scroll_to_me();
        }),
        ("preview", preview, |_| {}),
        ("settings", |_| {}, settings),
        ("sheet", |_| {}, sheet),
        ("tour", |_| {}, tour),
    ];
    for (tag, theme) in themes() {
        for (screen, set, open) in screens {
            let mut at = ALL_AT.to_vec();
            if showy(theme) {
                // Windows at 150 percent puts thin lines between pixels.
                at.push((1.5, "1.5x", 100));
                if screen == "main" {
                    at.extend(MAIN_AT);
                }
            }
            for (ppp, scale, text) in at {
                let name = format!("t-{tag}-{screen}-{scale}");
                if skipped(&name) {
                    continue;
                }
                let fake = FakeBackend::seeded();
                fake.update(|s| {
                    s.me.theme = theme;
                    s.me.text_size = TextSize(text);
                    set(s);
                });
                let mut h = window_at(fake, super::SIZE, ppp);
                h.run_ok();
                open(&mut h);
                h.run_ok();
                finish(dir, &name, &mut h);
            }
        }
    }
}
