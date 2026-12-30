//! Pictures in the viewer at their own size, a point for each pixel, seen
//! through a window that bars, keys or a drag move.

use super::viewer_pictures::{H, HERE, LINE, PLAN, THERE, button, choose, line, press, viewing};
use crate::ui_support::SIZE;
use crate::ui_support::a11y::focused_name;
use crate::ui_support::pictures::{icon, part, plan, plans};
use crate::ui_support::viewer::{reading_of, rect};
use egui::accesskit::Role;
use egui::{Event, Key, Rect};
use egui_kittest::kittest::{NodeT, Queryable};
use image::{ImageFormat, Rgb, RgbImage};
use project_transfer::pictures::Picture;
use project_transfer::viewer::{Got, Shown};
use std::io::Cursor;

/// The two as they are seen at their own size, and the window over the one
/// here.
fn at_own_size(h: &H) -> [Rect; 3] {
    let window = h.get_by_role_and_label(Role::ScrollView, "docs/plan.png here");
    [rect(h, HERE), rect(h, THERE), window.rect()]
}

fn turn_to_own_size(h: &mut H) {
    h.get_by_label("Actual size").click();
    h.run_ok();
}

#[test]
fn two_pictures_at_their_own_size_move_as_one() {
    let (_, mut h) = viewing(SIZE);
    turn_to_own_size(&mut h);
    let [here, there, window] = at_own_size(&h);
    assert_eq!(here.size(), egui::vec2(960.0, 600.0));
    assert_eq!(there.size(), here.size());
    assert_eq!(there.top(), here.top());
    let apart = there.left() - here.left();
    assert!(apart > window.width(), "{here:?} {there:?} {window:?}");
    // Each is a stop for the keyboard, and the keys move both from either.
    h.get_by_label("Next difference").focus();
    h.run_ok();
    let mut before = here;
    for stop in ["docs/plan.png here", "docs/plan.png on Desktop Swift Heron"] {
        press(&mut h, Key::Tab);
        assert_eq!(focused_name(&h), stop);
        for key in [Key::ArrowDown, Key::ArrowRight] {
            press(&mut h, key);
            let [here, there, _] = at_own_size(&h);
            let by = here.min - before.min;
            let down = key == Key::ArrowDown;
            let (along, across) = if down { (by.y, by.x) } else { (by.x, by.y) };
            assert!(
                (-21.0..-15.0).contains(&along),
                "{key:?} moved it by {by:?}"
            );
            assert_eq!(across, 0.0);
            assert_eq!(there.min - here.min, egui::vec2(apart, 0.0));
            before = here;
        }
    }
    // So does a drag, in either.
    for i in 0..2 {
        let from = at_own_size(&h)[2].center() + egui::vec2(i as f32 * apart, 0.0);
        let to = from + egui::vec2(12.0, -40.0);
        button(&mut h, from, true);
        h.event(Event::PointerMoved(to));
        h.run_ok();
        button(&mut h, to, false);
        let [here, there, _] = at_own_size(&h);
        assert_eq!(here.min - before.min, to - from, "in {i}");
        assert_eq!(there.min - here.min, egui::vec2(apart, 0.0));
        before = here;
    }
    // It stays there as its user goes on to another way, and to the next
    // size and back.
    let [here, _, window] = at_own_size(&h);
    choose(&mut h, "Slider");
    let both = h
        .get_by_role_and_label(Role::ScrollView, "Both copies")
        .rect();
    let line = rect(&h, LINE).shrink(8.0);
    assert_eq!(line.size(), here.size());
    assert_eq!(line.top() - both.top(), here.top() - window.top());
    choose(&mut h, "Side by side");
    turn_to_own_size(&mut h);
    assert!(rect(&h, HERE).width() < 500.0);
    turn_to_own_size(&mut h);
    assert_eq!(at_own_size(&h)[0], here);
}

/// As a text opens at its first difference.
#[test]
fn pictures_at_their_own_size_open_at_the_first_place_that_differs() {
    let (_, mut h) = viewing([900.0, 600.0]);
    turn_to_own_size(&mut h);
    let [here, _, window] = at_own_size(&h);
    let places = plans().compared.unwrap().places;
    let middle = (places[0].min[1] + places[0].max[1]) as f32 / 2.0;
    let off = here.top() + middle - window.center().y;
    assert!(off.abs() < 2.0, "{off} from the middle of {window:?}");
}

/// As the ones for texts do. In a window that shows all of the pictures,
/// all of the places are in sight.
#[test]
fn buttons_go_from_one_place_that_differs_to_the_next() {
    let next = "Next difference";
    let (file, mut h) = viewing([900.0, 600.0]);
    assert!(h.query_by_label(next).is_none());
    turn_to_own_size(&mut h);
    let places = plans().compared.unwrap().places;
    // The place number `n` is in sight, on either side of the line too.
    let shows = |h: &H, n: usize| {
        let said = format!("Difference {} of 3", n + 1);
        assert!(h.query_by_label(&said).is_some(), "not at {n}");
        let slider = h.query_by_label(LINE).is_some();
        let (all, window) = match slider {
            true => (rect(h, LINE).shrink(8.0), rect(h, "Both copies")),
            false => (rect(h, HERE), at_own_size(h)[2]),
        };
        let at = |i: usize| (places[n].min[i] + places[n].max[i]) as f32 / 2.0;
        let middle = all.min + egui::vec2(at(0), at(1));
        assert!(window.contains(middle), "{n}: {middle:?} {window:?}");
        if slider {
            let off = line(h).0 - f64::from(at(0) / 9.6);
            assert!(off.abs() < 0.1, "{n}: {:?}", line(h));
        }
    };
    // A tip of the same words can be over one.
    let off = |h: &H, name| {
        let button = h.get_by_role_and_label(Role::Button, name);
        button.accesskit_node().is_disabled()
    };
    for way in ["Side by side", "Slider"] {
        choose(&mut h, way);
        shows(&h, 0);
        assert!(off(&h, "Previous difference") && !off(&h, next));
        h.get_by_label(next).focus();
        for n in [1, 2] {
            press(&mut h, Key::Enter);
            shows(&h, n);
        }
        // Off, it keeps the keyboard.
        assert!(off(&h, next));
        assert_eq!(focused_name(&h), next);
        for n in [1, 0] {
            let back = h.get_by_role_and_label(Role::Button, "Previous difference");
            back.click();
            h.run_ok();
            shows(&h, n);
        }
    }
    // The next opening starts at the first one again.
    h.get_by_role_and_label(Role::Button, next).click();
    h.run_ok();
    shows(&h, 1);
    let mut file = file;
    file.next_of(PLAN, plans());
    file.both();
    h.run_ok();
    shows(&h, 0);
}

/// It starts at the first place that differs, as the window over the two
/// does, and is taken hold of where that is.
#[test]
fn the_line_is_in_sight_at_their_own_size() {
    let (_, mut h) = viewing([700.0, 600.0]);
    choose(&mut h, "Slider");
    assert_eq!(line(&h).0, 50.0);
    turn_to_own_size(&mut h);
    let window = h
        .get_by_role_and_label(Role::ScrollView, "Both copies")
        .rect();
    let all = rect(&h, LINE).shrink(8.0);
    let place = plans().compared.unwrap().places[0];
    let first = f64::from((place.min[0] + place.max[0]) as f32 / 2.0);
    assert!((line(&h).0 - first / 9.6).abs() < 0.1, "{:?}", line(&h));
    assert!(window.x_range().contains(all.left() + first as f32));
    let to = egui::pos2(all.left() + 240.0, window.center().y);
    button(&mut h, to, true);
    button(&mut h, to, false);
    assert!((line(&h).0 - 25.0).abs() < 0.5, "{:?}", line(&h));
    // A drag moves the line, and not what is under it.
    assert_eq!(rect(&h, LINE).shrink(8.0), all);
}

/// Of the screenshot of a very long page not every pixel is kept. Made
/// larger again its text would be a blur, so it is as large as what there
/// is, and the viewer says how large that is.
#[test]
fn a_picture_too_long_to_keep_all_of_is_as_large_as_what_is_kept() {
    let png = |long| {
        let mut bytes = Cursor::new(Vec::new());
        let page = RgbImage::from_fn(300, long, |x, y| Rgb([(x / 2) as u8, (y / 40) as u8, 90]));
        page.write_to(&mut bytes, ImageFormat::Png).unwrap();
        bytes.into_inner()
    };
    let alone = Shown::build(Some(Ok(part(&png(9_000)))), None);
    let two = Shown::build(Some(Ok(part(&png(9_000)))), Some(Ok(part(&png(8_000)))));
    for (shown, said) in [
        (
            alone,
            "The picture is shown at 91% of its size, as it is too",
        ),
        (two, "Both are shown at 91% of their size, as they are too"),
    ] {
        let (file, mut h) = reading_of([900.0, 600.0], "page.png", shown);
        h.input_mut().max_texture_side = Some(8_192);
        file.both();
        h.run_ok();
        // All of it in the window is smaller yet, which needs no words.
        assert!(h.query_by_label_contains("of its size").is_none());
        turn_to_own_size(&mut h);
        h.get_by_label_contains(said);
        let page = rect(&h, "page.png here, a PNG picture, 300 by 9000");
        assert!((page.height() - 8_192.0).abs() < 0.1, "{page:?}");
        assert!((page.width() - 273.0).abs() < 0.1, "{page:?}");
    }
}

/// What this app can't read itself this computer made a smaller copy of, or
/// the other one, which may not even have the file.
#[test]
fn a_smaller_copy_of_a_picture_is_said_to_be_of_the_computer_that_made_it() {
    let got = || {
        let large = Got::within(part(&plan()), 1);
        let kind = large.lacks_still().unwrap();
        let read = Picture::read(&plan()).unwrap();
        let still = Picture::still(kind, (**read.pixels.largest()).clone());
        Some(Ok(large.with(Some(still.sized(Some([9_600, 6_000]))))))
    };
    let by = |who| format!("The picture is shown at 10% of its size, as {who} smaller copy.");
    let cases = [
        (
            Shown::of(got(), None),
            by("this computer could only make a"),
        ),
        (Shown::of(None, got()), by("Desktop Swift Heron sent a")),
    ];
    for (shown, said) in cases {
        let (file, mut h) = reading_of([900.0, 600.0], PLAN, shown);
        file.both();
        h.run_ok();
        turn_to_own_size(&mut h);
        h.get_by_label(&said);
    }
}

/// One larger than its room moves by a drag. One that fits shows as it does
/// anyway, and an icon larger than it is.
#[test]
fn a_picture_alone_shows_at_its_own_size() {
    let alone = |bytes: &[u8]| Shown::build(Some(Ok(part(bytes))), None);
    let (file, mut h) = reading_of([900.0, 600.0], PLAN, alone(&plan()));
    file.both();
    h.run_ok();
    turn_to_own_size(&mut h);
    let before = rect(&h, HERE);
    assert_eq!(before.size(), egui::vec2(960.0, 600.0));
    let from = egui::pos2(450.0, 350.0);
    button(&mut h, from, true);
    h.event(Event::PointerMoved(from - egui::vec2(30.0, 50.0)));
    h.run_ok();
    button(&mut h, from - egui::vec2(30.0, 50.0), false);
    let moved = rect(&h, HERE).min - before.min;
    assert_eq!(moved, egui::vec2(-30.0, -50.0));

    let icon = icon(32, [214, 92, 120]);
    let (file, mut h) = reading_of(SIZE, "icons/flower.png", alone(&icon));
    file.both();
    h.run_ok();
    let name = "icons/flower.png here, a PNG picture, 32 by 32";
    let before = rect(&h, name);
    assert_eq!(before.width(), 128.0);
    turn_to_own_size(&mut h);
    assert_eq!(rect(&h, name), before);
    let window = h.query_by_role_and_label(Role::ScrollView, "icons/flower.png here");
    assert!(window.is_none(), "it scrolls");
}

/// Beside each other two have half the room each, so one that fits in all of
/// it scrolls only there.
#[test]
fn two_that_fit_one_over_the_other_scroll_side_by_side_alone() {
    let (_, mut h) = viewing([1_300.0, 1_000.0]);
    turn_to_own_size(&mut h);
    assert_eq!(rect(&h, HERE).size(), egui::vec2(960.0, 600.0));
    let scrolls = |h: &H, name| h.query_by_role_and_label(Role::ScrollView, name).is_some();
    assert!(scrolls(&h, "docs/plan.png here"));
    let close = rect(&h, "Close");
    choose(&mut h, "Difference");
    assert!(!scrolls(&h, "What differs"));
    let differs = h.get_by_label_contains("Where the two differ").rect();
    assert_eq!(differs.size(), egui::vec2(960.0, 600.0));
    assert_eq!(rect(&h, "Close"), close, "the sheet got another height");
}
