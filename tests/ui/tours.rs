//! A tour points at the controls as they are drawn and has no action of
//! its own: nothing under its player can be pressed.
use super::compact_reveal::click_at;
use crate::ui_support::a11y::{focused_name, name as name_of, upright_bars};
use crate::ui_support::pixels::grab;
use crate::ui_support::tours::{ALL, backend, host, start};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, SMALLEST, build, with_pair_prompt};
use egui::{Key, accesskit::Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::ui::App;

fn click(h: &mut Harness<'static, App>, name: &str) {
    h.get_by_label(name).click_accesskit();
    h.run_steps(5);
}

/// The app in a window `size` points large, with what the tour `name` is
/// of open.
fn opened(name: &str, size: [f32; 2]) -> (std::sync::Arc<FakeBackend>, Harness<'static, App>) {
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
fn the_light_is_on_a_control_in_sight_and_the_player_is_never_over_it() {
    let sizes = [SIZE, SMALLEST, [733., 480.], [550., 360.], [450., 300.]];
    for size in sizes {
        for (name, _) in ALL {
            let (_, mut h) = opened(name, size);
            if h.query_by_label(&format!("Tour · {name}")).is_none() {
                // The two buttons of this sheet take the whole of a narrow row.
                assert_eq!((name, size), ("Preview", [450., 300.]));
                continue;
            }
            start(&mut h, name);
            click(&mut h, "Pause");
            click(&mut h, "Options");
            click(&mut h, "Reduce motion");
            loop {
                h.run_steps(12);
                let title = name_of(&h.get_all_by_role(Role::Heading).last().unwrap());
                let at = format!("{name} at {size:?}, {title:?}");
                let shows = h.state().tour_shows(&h.ctx);
                let [lit, strip] = shows.unwrap_or_else(|| panic!("{at}: no light"));
                assert!(h.ctx.content_rect().contains_rect(lit), "{at}: {lit}");
                assert!(lit.width() >= 12. && lit.height() >= 12., "{at}: {lit}");
                // Of what is too tall for the window, enough shows.
                let hidden = strip.intersect(lit).height().max(0.);
                let shown = lit.height() - hidden;
                assert!(hidden < 3. || shown >= 24., "{at}: {lit} {strip}");
                let mut bars = upright_bars(&h).into_iter();
                assert!(!bars.any(|b| strip.intersects(b)), "{at}: it scrolls");
                let next = h.get_by_label("Next");
                if next.accesskit_node().is_disabled() {
                    break;
                }
                next.click_accesskit();
            }
        }
    }
}

/// Nobody can press a sheet's own buttons during its tour, so in a low
/// window they make room for what it tells of.
#[test]
fn a_low_window_shows_both_ends_of_what_a_step_in_a_sheet_tells_of() {
    #[rustfmt::skip]
    let steps = [
        ("Settings", "Choose where projects go", ["Projects folder", "Choose folder"]),
        ("Settings", "Make it comfortable", ["Text size", "200%"]),
        ("Settings", "Check for changes", ["Check starred projects for changes", "1 hour"]),
        ("Computers", "Pair a computer", ["On this network", "Pair"]),
        ("Computers", "Choose what it may do", [
            "Can push to this computer (overwrites files here)",
            "Can pull from this computer (reads files here)",
        ]),
        ("Writing a command", "Let another computer run it", ["Remote runs", "Desktop Swift Heron"]),
    ];
    let mut cut = Vec::new();
    for size in [[733., 480.], [550., 360.], [450., 300.]] {
        for (name, title, ends) in steps {
            let (_, mut h) = opened(name, size);
            start(&mut h, name);
            click(&mut h, "Pause");
            while h.query_by_label(title).is_none() {
                click(&mut h, "Next");
            }
            h.run_steps(20);
            let [lit, strip] = h.state().tour_shows(&h.ctx).expect("a light");
            for end in ends {
                // What only holds others, such as the sheet, has no place.
                let all = h.query_all_by_label_contains(end);
                let all = all.filter(|n| n.accesskit_node().bounding_box().is_some());
                let all = all.map(|n| n.rect());
                let whole = |r: egui::Rect| lit.expand(1.).contains_rect(r) && !strip.intersects(r);
                if !all.into_iter().any(whole) {
                    cut.push(format!("{name}, {title}, at {size:?}: {end}"));
                }
            }
        }
    }
    assert!(cut.is_empty(), "{cut:#?}");
}

#[test]
fn a_tour_leaves_no_part_of_the_window_unpainted() {
    let some = [
        ("Projects", SIZE),
        ("Settings", [550., 360.]),
        ("Commands", [450., 300.]),
    ];
    for (name, size) in some {
        let mut h = build(backend(name), Box::new(NoPicker), size, 1., true);
        host(&mut h, name);
        start(&mut h, name);
        assert_eq!(grab(&mut h).unpainted(), 0, "{name} at {size:?}");
    }
}

#[test]
fn a_tour_leaves_out_what_does_not_show() {
    let mut h = build(FakeBackend::empty(), Box::new(NoPicker), SIZE, 1., false);
    start(&mut h, "Projects");
    // There is no list to arrange without a project.
    h.get_by_label_contains("Projects  ·  1 of 4");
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

#[test]
fn a_sheet_scrolls_for_its_tour_and_is_where_it_was_after_it() {
    // In the smaller window the player goes to its top for the last step.
    for (name, size, first) in [
        ("Settings", SMALLEST, "Projects folder"),
        ("Writing a command", [450., 300.], "Label"),
    ] {
        let (_, mut h) = opened(name, size);
        // None once it is scrolled out of sight.
        let place = |h: &Harness<'static, App>| {
            let field = h.query_all_by_label(first).last();
            field.map(|f| f.rect())
        };
        let before = place(&h);
        assert!(before.is_some(), "{name}");
        start(&mut h, name);
        let mut moved = false;
        while !h.get_by_label("Next").accesskit_node().is_disabled() {
            click(&mut h, "Next");
            h.run_steps(20);
            moved |= place(&h) != before;
        }
        assert!(moved, "{name}");
        click(&mut h, "End tour");
        assert_eq!(place(&h), before, "{name}");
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
    h.run_steps(115);
    h.get_by_label("Play next");
    h.get_by_label_contains("New project starts with");
    click(&mut h, "Next");
    h.get_by_label("Pair the computers");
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
    h.run_steps(900);
    h.get_by_label_contains("Projects  ·  5 of 5");
    click(&mut h, "Restart tour");
    h.get_by_label_contains("Projects  ·  1 of 5");
    click(&mut h, "End tour");
    assert!(h.query_by_label("Pause").is_none());
    assert!(fake.actions().is_empty());
}
