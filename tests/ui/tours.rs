//! A tour points at the controls as they are drawn and has no action of
//! its own: nothing under its player can be pressed.
use super::compact_reveal::click_at;
use crate::ui_support::a11y::focused_name;
use crate::ui_support::tours::{ALL, backend, host, start};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, SMALLEST, build, with_pair_prompt};
use egui::{Key, accesskit::Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::ui::App;

pub(super) fn click(h: &mut Harness<'static, App>, name: &str) {
    h.get_by_label(name).click_accesskit();
    h.run_steps(5);
}

/// The app in a window `size` points large, with what the tour `name` is
/// of open.
pub(super) fn opened(
    name: &str,
    size: [f32; 2],
) -> (std::sync::Arc<FakeBackend>, Harness<'static, App>) {
    let fake = backend(name);
    let mut h = build(fake.clone(), Box::new(NoPicker), size, 1., false);
    host(&mut h, name);
    (fake, h)
}

#[test]
fn every_tour_needs_two_choices_and_cannot_press_the_controls_under_it() {
    for (name, steps) in ALL {
        let (fake, mut h) = opened(name, SMALLEST);
        let before = fake.actions();
        let offer = format!("Tour · {name}");
        click(&mut h, &offer);
        assert!(h.query_by_label("Pause").is_none(), "{name}");
        // The sheet under it has a button of that name too.
        let cancel = h.get_all_by_label("Cancel").last().unwrap();
        cancel.click_accesskit();
        h.run_steps(5);
        h.get_by_label(&offer).focus();
        h.run_steps(2);
        h.key_press(Key::Enter);
        h.run_steps(5);
        click(&mut h, "Mute");
        click(&mut h, "Start tour");
        click(&mut h, "Pause");
        for n in 1..=steps {
            h.get_by_label_contains(&format!("{name}  ·  {n} of {steps}"));
            // What the light is on, by the pointer: it is under the player.
            let [lit, _] = h.state().tour_shows(&h.ctx).expect("a light");
            click_at(&mut h, lit.center());
            h.run_steps(3);
            h.get_by_label("Resume");
            if n != steps {
                click(&mut h, "Next");
            }
        }
        click(&mut h, "Previous");
        click(&mut h, "Replay step");
        h.get_by_label("Pause");
        h.key_press(Key::Escape);
        h.run_steps(5);
        assert!(h.query_by_label("End tour").is_none(), "{name}");
        // The sheet it is of stays, with the keyboard where it was.
        h.get_by_label(&offer);
        assert_eq!(focused_name(&h), offer);
        assert_eq!(fake.actions().len(), before.len(), "{:?}", fake.actions());
    }
}

#[test]
fn a_tour_leaves_out_what_does_not_show() {
    let mut h = build(FakeBackend::empty(), Box::new(NoPicker), SIZE, 1., false);
    start(&mut h, "Projects");
    // There is no list to arrange without a project.
    h.get_by_label_contains("Projects  ·  1 of 5");
    click(&mut h, "Next");
    h.get_by_label("Start with a folder");
    click(&mut h, "Next");
    h.get_by_label("Pair the computers");
}

#[test]
fn a_tour_gives_way_to_a_request_from_another_computer() {
    for name in ["Projects", "Settings"] {
        let (fake, mut h) = opened(name, SIZE);
        start(&mut h, name);
        h.get_by_label("Pause");
        fake.update(with_pair_prompt);
        h.run_steps(4);
        assert!(h.query_by_label("End tour").is_none(), "{name}");
        // It doesn't come back once the request is answered.
        fake.update(|s| s.pair_prompt = None);
        h.run_steps(4);
        assert!(h.query_by_label("End tour").is_none(), "{name}");
    }
}

#[test]
fn help_starts_every_tour_but_the_one_of_a_preview() {
    for (name, steps) in ALL {
        if name == "Preview" {
            continue;
        }
        let fake = backend(name);
        let mut h = build(fake.clone(), Box::new(NoPicker), SIZE, 1., false);
        click(&mut h, "Home");
        click(&mut h, "Help");
        click(&mut h, "Tours");
        let go = format!("Start the tour {name}");
        click(&mut h, &go);
        h.run_steps(8);
        click(&mut h, "Start tour");
        h.get_by_label_contains(&format!("{name}  ·  1 of {steps}"));
        click(&mut h, "End tour");
        assert!(fake.actions().is_empty(), "{name}: {:?}", fake.actions());
    }
}

#[test]
fn help_offers_no_tour_of_a_project_without_one() {
    let mut h = build(FakeBackend::empty(), Box::new(NoPicker), SIZE, 1., false);
    click(&mut h, "Help");
    click(&mut h, "Tours");
    for (name, _) in ALL {
        let go = format!("Start the tour {name}");
        let Some(go) = h.query_by_label(&go) else {
            assert_eq!(name, "Preview");
            continue;
        };
        let of_a_project = ["Folders", "Transfers", "Commands", "Writing a command"];
        let off = go.accesskit_node().is_disabled();
        assert_eq!(off, of_a_project.contains(&name), "{name}");
    }
}

/// With little room the buttons are marks alone, and their names lie over
/// the words of the step.
#[test]
fn the_name_of_a_mark_shows_until_the_keyboard_presses_it() {
    let (_, mut h) = opened("Commands", [450., 300.]);
    start(&mut h, "Commands");
    let mut shows = |go: &str, press: bool| {
        h.get_by_role_and_label(Role::Button, go).focus();
        h.run_steps(3);
        if press {
            h.key_press(Key::Enter);
            h.run_steps(5);
        }
        assert_eq!(focused_name(&h), go);
        h.query_all_by_label("Next").count() - 1
    };
    assert_eq!(shows("Next", false), 1);
    assert_eq!(shows("Next", true), 0);
    assert_eq!(shows("Next", true), 0);
    assert_eq!(shows("Pause", false), 0);
    assert_eq!(shows("Next", false), 1);
}

#[test]
fn the_keyboard_can_watch_silently_at_its_own_pace_then_return_to_the_opener() {
    let fake = FakeBackend::empty();
    let mut h = super::proposals_race::timed(&fake);
    h.run_steps(6);
    h.get_by_label("Tour · Projects").focus();
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(5);
    h.get_by_label("Start tour");
    click(&mut h, "Options");
    click(&mut h, "Pause after each step");
    click(&mut h, "Options");
    click(&mut h, "1.5× speed");
    click(&mut h, "Mute");
    click(&mut h, "Start tour");
    h.run_steps(150);
    h.get_by_label("Play next");
    h.get_by_label_contains("Home shows which");
    click(&mut h, "Next");
    h.get_by_label("Start with a folder");
    click(&mut h, "Resume");
    h.input_mut().focused = false;
    h.run_steps(3);
    h.get_by_label("Resume");
    h.input_mut().focused = true;
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert_eq!(focused_name(&h), "Tour · Projects");
    assert!(fake.actions().is_empty());
}

#[test]
fn the_keyboard_is_never_left_on_a_step_button_that_turned_off() {
    let (_, mut h) = opened("Scratchpad", SIZE);
    start(&mut h, "Scratchpad");
    h.get_by_label("Next").focus();
    for _ in 0..2 {
        h.key_press(Key::Enter);
        h.run_steps(5);
    }
    assert_eq!(focused_name(&h), "Pause");
    h.get_by_label("Previous").focus();
    for _ in 0..2 {
        h.key_press(Key::Enter);
        h.run_steps(5);
    }
    assert_eq!(focused_name(&h), "Pause");
}

#[test]
fn the_spotlight_blocks_repeated_pointer_clicks_and_the_last_step_stops() {
    let fake = FakeBackend::seeded();
    let mut h = super::proposals_race::timed(&fake);
    h.run_steps(5);
    h.get_by_label("Tour · Projects").focus();
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(5);
    assert_eq!(focused_name(&h), "Start tour");
    h.key_press(Key::Enter);
    h.run_steps(5);
    assert_eq!(focused_name(&h), "Pause");
    for _ in 0..2 {
        h.get_by_label("New project").click();
        h.run_steps(3);
        h.get_by_label("Pause");
    }
    h.run_steps(1100);
    h.get_by_label_contains("Projects  ·  6 of 6");
    click(&mut h, "Restart tour");
    h.get_by_label_contains("Projects  ·  1 of 6");
    click(&mut h, "End tour");
    assert!(h.query_by_label("Pause").is_none());
    assert!(fake.actions().is_empty());
}

/// So does a copy that was just opened, where its system never says that
/// it has the keyboard.
#[test]
fn a_tour_can_be_worked_in_a_window_that_counts_as_behind_another_one() {
    let fake = FakeBackend::seeded();
    let mut h = super::proposals_race::timed(&fake);
    h.input_mut().focused = false;
    h.run_steps(6);
    start(&mut h, "Projects");
    h.get_by_label("Pause");
    for (press, then, step) in [
        ("Pause", "Resume", 1),
        ("Next", "Resume", 2),
        ("Resume", "Pause", 2),
        ("Next", "Pause", 3),
        ("Replay step", "Pause", 3),
    ] {
        click(&mut h, press);
        h.get_by_label(then);
        h.get_by_label_contains(&format!("Projects  ·  {step} of 6"));
    }
    h.run_steps(800);
    h.get_by_label("Restart tour");
    h.get_by_label_contains("Projects  ·  6 of 6");
    assert!(fake.actions().is_empty());
}

/// The same button is Resume in a tour that is paused.
#[test]
fn pause_pressed_as_the_window_goes_from_the_front_pauses() {
    let (_, mut h) = opened("Projects", SIZE);
    start(&mut h, "Projects");
    h.get_by_label("Pause").click_accesskit();
    h.input_mut().focused = false;
    h.run_steps(3);
    h.get_by_label("Resume");
}

/// No frame is drawn then that would pause it.
#[test]
fn a_tour_pauses_as_its_window_is_minimized_or_covered() {
    for minimized in [true, false] {
        let (_, mut h) = opened("Projects", SIZE);
        start(&mut h, "Projects");
        h.get_by_label("Pause");
        let mut input = h.input().clone();
        let window = input.viewports.entry(input.viewport_id).or_default();
        window.minimized = Some(minimized);
        window.occluded = Some(!minimized);
        let (ctx, app) = (h.ctx.clone(), h.state_mut());
        let mut frame = eframe::Frame::_new_kittest();
        let _ = ctx.run_logic(&input, |ctx| eframe::App::logic(app, ctx, &mut frame));
        h.run_steps(3);
        click(&mut h, "Resume");
        h.get_by_label("Pause");
    }
}
