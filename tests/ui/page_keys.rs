//! Page Up, Page Down, Home and End in an area of controls that scrolls,
//! as Help says: they move the keyboard by what shows, or to either end,
//! and the area follows.

use crate::ui_support::a11y::{focused, focused_name};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build};
use egui::accesskit::Role;
use egui::{Key, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::ui::App;
use uuid::Uuid;

type H = Harness<'static, App>;

/// The seed with 30 more projects, project-0 to project-29.
fn many() -> H {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let first = s.projects[0].clone();
        for n in 0..30 {
            let mut p = first.clone();
            p.id = Uuid::from_u128(1000 + n);
            p.name = format!("project-{n}");
            s.projects.push(p);
        }
    });
    let mut h = build(fake, Box::new(NoPicker), SIZE, 1.0, false);
    h.run_ok();
    h
}

fn key(h: &mut H, k: Key) {
    h.key_press(k);
    // The area follows the keyboard over the next passes.
    for _ in 0..3 {
        h.run_ok();
    }
}

fn window(h: &H) -> Rect {
    Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(SIZE[0], SIZE[1]))
        .intersect(h.ctx.content_rect())
}

/// The control with the keyboard is in sight.
fn shows(h: &H) -> bool {
    let r = focused(h).expect("a control has the keyboard").rect();
    window(h).contains_rect(r)
}

fn number(name: &str) -> usize {
    name.trim_start_matches("project-").parse().unwrap_or(0)
}

#[test]
fn page_keys_home_and_end_move_through_the_project_list() {
    let mut h = many();
    h.get_by_role_and_label(Role::Button, "project-0").focus();
    h.run_ok();
    key(&mut h, Key::PageDown);
    let after = focused_name(&h);
    assert!(
        after.starts_with("project-") && number(&after) > 3,
        "{after}"
    );
    assert!(shows(&h), "{after} is in sight");
    key(&mut h, Key::PageUp);
    assert!(
        number(&focused_name(&h)) < number(&after),
        "{}",
        focused_name(&h)
    );
    // The last control in the list: Pull, on the project only the other
    // computer has.
    key(&mut h, Key::End);
    assert_eq!(focused_name(&h), "Pull seed-catalog");
    assert!(shows(&h));
    key(&mut h, Key::Home);
    assert_eq!(focused_name(&h), "garden-planner");
    assert!(shows(&h));
}

#[test]
fn end_and_home_reach_the_ends_of_settings() {
    let mut h = build(
        FakeBackend::seeded(),
        Box::new(NoPicker),
        [900.0, 600.0],
        1.0,
        false,
    );
    h.run_ok();
    h.get_by_role_and_label(Role::Button, "Settings").focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    h.run_ok();
    // In a field, Home and End move in its text: from a button.
    let first = "Keep files that transfers replace or delete here";
    h.get_by_label("Advanced").click_accesskit();
    h.run_ok();
    h.get_by_role_and_label(Role::Button, "Add a type").focus();
    h.run_ok();
    key(&mut h, Key::End);
    let last = focused_name(&h);
    assert!(!["Add a type", ""].contains(&last.as_str()), "{last}");
    assert!(shows(&h), "{last} is in sight");
    key(&mut h, Key::Home);
    assert_eq!(focused_name(&h), first);
    assert!(shows(&h));
}
