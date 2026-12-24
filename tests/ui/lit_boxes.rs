//! What lights a control up (the pointer, a press, the keyboard) touches
//! nothing that is not its own.

use crate::ui_support::{FakeBackend, lit, pixels, shots, ui_harness};
use egui::accesskit::Role;
use egui::epaint::RectShape;
use egui::{Rect, Shape};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;
use std::sync::Mutex;
use std::thread;

/// What the check finds on every screen in `theme`, at `ppp` pixels to a point.
fn found(theme: ThemeChoice, ppp: f32) -> Vec<String> {
    shots::check_all(Some((theme, ppp)), lit::faults)
}

fn none(faults: &[String]) {
    let all = faults.join("\n");
    assert!(faults.is_empty(), "{} faults:\n{all}", faults.len());
}

#[test]
fn nothing_touches_a_lit_control_in_dark() {
    none(&found(ThemeChoice::Dark, 1.0));
}

#[test]
fn nothing_touches_a_lit_control_in_cartoon() {
    none(&found(ThemeChoice::Cartoon, 1.0));
}

#[test]
fn nothing_touches_a_lit_control_in_high_contrast() {
    none(&found(ThemeChoice::HighContrast, 2.0));
}

/// The rest of the looks differ from those three in little but colour. For a
/// change to the looks themselves.
#[test]
#[ignore = "lays every screen out in every look, which takes minutes"]
fn nothing_touches_a_lit_control_in_any_look() {
    let looks = pixels::themes().flat_map(|(_, theme)| [(theme, 1.0), (theme, 2.0)]);
    let looks = Mutex::new(looks);
    let some = || {
        let mut all = Vec::new();
        loop {
            let next = looks.lock().unwrap().next();
            let Some((theme, ppp)) = next else { return all };
            all.extend(found(theme, ppp));
        }
    };
    let all: Vec<_> = thread::scope(|s| {
        let cores = thread::available_parallelism().map_or(1, usize::from);
        let each: Vec<_> = (0..cores).map(|_| s.spawn(some)).collect();
        each.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    none(&all);
}

/// Whether the last frame drew a rectangle at `at` that `fits`.
fn drew(h: &Harness<'static, App>, at: Rect, fits: impl Fn(&RectShape) -> bool) -> bool {
    h.output().shapes.iter().any(|s| match &s.shape {
        Shape::Rect(r) => {
            (r.rect.min - at.min).length() < 0.1 && (r.rect.max - at.max).length() < 0.1 && fits(r)
        }
        _ => false,
    })
}

/// The checks above go by where each control says it lights up: that is
/// where it draws its fill under the pointer and its ring with the keyboard.
#[test]
fn a_control_lights_up_where_it_says() {
    let mut h = ui_harness(FakeBackend::seeded());
    h.run_ok();
    for label in ["Sort", "Help", "Star", "Delete project", "Add folder"] {
        let at = lit::box_of(&h, label);
        h.get_by_role_and_label(Role::Button, label).hover();
        h.run_ok();
        assert!(
            drew(&h, at, |r| r.fill.a() > 0),
            "{label} under the pointer"
        );
        h.get_by_role_and_label(Role::Button, label).focus();
        h.run_ok();
        assert!(
            drew(&h, at, |r| r.stroke.width > 1.0),
            "{label} with the keyboard"
        );
    }
    h.get_by_role_and_label(Role::Button, "Help").click();
    h.run_ok();
    let text = lit::box_of(&h, "Help text");
    h.get_by_label("Help text").focus();
    h.run_ok();
    assert!(drew(&h, text, |r| r.stroke.width > 1.0), "a text to read");
}
