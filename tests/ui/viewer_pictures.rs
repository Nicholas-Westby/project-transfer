//! Two pictures in the viewer: side by side, one over the other with a line
//! to drag, and what differs.

use super::viewer_slider::tab_to_line;
use crate::ui_support::a11y::{focused_name, nodes};
use crate::ui_support::pictures::{both, icon, plan, plan_there, plans, video};
use crate::ui_support::viewer::{Reading, reading_of, rect};
use crate::ui_support::{SIZE, SMALLEST};
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::ui::App;
use project_transfer::viewer::{Alike, Shown};

pub type H = Harness<'static, App>;

pub const PLAN: &str = "docs/plan.png";
pub const HERE: &str = "docs/plan.png here, a PNG picture, 960 by 600";
pub const THERE: &str = "docs/plan.png on Desktop Swift Heron, a PNG picture, 960 by 600";
pub const LINE: &str = "Line between the copy here and the one on Desktop Swift Heron";

pub fn viewing(size: [f32; 2]) -> (Reading, H) {
    let (file, mut h) = reading_of(size, PLAN, plans());
    file.both();
    h.run_ok();
    (file, h)
}

/// Chooses how the two are held against each other.
pub fn choose(h: &mut H, way: &str) {
    h.get_by_label(way).click();
    h.run_ok();
}

/// Where the line is, in hundredths, and what a screen reader hears of it.
pub fn line(h: &H) -> (f64, String) {
    let line = h.get_by_role_and_label(Role::Slider, LINE);
    let line = line.accesskit_node();
    (line.numeric_value().unwrap(), line.value().unwrap())
}

pub fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_ok();
}

pub fn button(h: &mut H, at: Pos2, pressed: bool) {
    h.event(Event::PointerMoved(at));
    h.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.run_ok();
}

fn pictures(h: &H) -> Vec<Rect> {
    let all = nodes(h).into_iter();
    let pictures = all.filter(|n| n.accesskit_node().role() == Role::Image);
    pictures.map(|n| n.rect()).collect()
}

#[test]
fn two_pictures_show_side_by_side_as_large_as_each_other() {
    let (_, h) = viewing(SIZE);
    let (here, there) = (rect(&h, HERE), rect(&h, THERE));
    assert!(here.right() < there.left(), "{here:?} {there:?}");
    assert_eq!(here.size(), there.size());
    assert_eq!(here.top(), there.top());
    // All of each, in its own proportions.
    let shape = here.width() / here.height();
    assert!((shape - 1.6).abs() < 0.01, "{shape}");
    h.get_by_label("3.1% of the picture differs, in 3 places.");
}

#[test]
fn how_they_are_held_against_each_other_stays_for_the_next_two() {
    let (mut file, mut h) = viewing(SIZE);
    choose(&mut h, "Slider");
    tab_to_line(&mut h);
    press(&mut h, Key::ArrowRight);
    assert_eq!(line(&h).0, 52.0);
    file.next_of("docs/other.png", plans());
    h.run_ok();
    file.opens();
    file.both();
    h.run_ok();
    // The line starts in the middle again.
    assert_eq!(line(&h).0, 50.0);
}

#[test]
fn the_keyboard_starts_at_the_way_that_is_chosen() {
    let (mut file, mut h) = viewing(SIZE);
    assert_eq!(focused_name(&h), "Side by side");
    choose(&mut h, "Difference");
    // Also where the copies come in one by one.
    for waits in [false, true] {
        file.next_of("docs/other.png", plans());
        h.run_ok();
        file.opens();
        if waits {
            h.run_ok();
            file.here();
            h.run_ok();
        }
        file.both();
        h.run_ok();
        assert_eq!(focused_name(&h), "Difference", "one by one: {waits}");
    }
}

#[test]
fn what_differs_shows_in_one_picture_and_in_words() {
    // Two that show the same have nothing that a colour could stand for.
    let mut same = both(&plan(), &plan());
    same.alike = None;
    let (file, mut h) = reading_of(SIZE, PLAN, same);
    file.both();
    h.run_ok();
    choose(&mut h, "Difference");
    h.get_by_label("The same picture, pixel for pixel. Only its file differs.");
    assert!(h.query_by_label("Strong").is_none());

    let (_, mut h) = viewing(SMALLEST);
    choose(&mut h, "Difference");
    h.get_by_label("Where the two differ. 3.1% of the picture differs, in 3 places.");
    assert_eq!(pictures(&h).len(), 1);
    h.get_by_label("Slight");
    h.get_by_label("Strong");
}

#[test]
fn nothing_moves_as_its_user_goes_from_one_to_the_next() {
    for size in [SIZE, SMALLEST, [600.0, 400.0], [450.0, 300.0]] {
        let (_, mut h) = viewing(size);
        let mut last = None;
        for way in ["Side by side", "Slider", "Difference"] {
            choose(&mut h, way);
            let now = (rect(&h, "Side by side"), rect(&h, "Close"));
            assert_eq!(*last.get_or_insert(now), now, "{way} at {size:?}");
        }
    }
}

/// Not even as the other copy, which takes longer to read, comes to it.
#[test]
fn a_picture_stays_where_it_is_until_the_other_one_is_there() {
    for way in ["Side by side", "Slider"] {
        let (mut file, mut h) = viewing(SIZE);
        choose(&mut h, way);
        file.next_of(PLAN, plans());
        file.here();
        h.run_steps(3);
        h.get_by_label("Reading the copy on Desktop Swift Heron…");
        let alone = rect(&h, HERE);
        file.both();
        h.run_ok();
        let all = pictures(&h).first().copied();
        let at = all.unwrap_or_else(|| rect(&h, LINE));
        match way {
            // What takes the pointer goes on round the picture.
            "Slider" => {
                assert!(
                    alone.center().distance(at.center()) < 1.0,
                    "{alone:?} {at:?}"
                );
                assert_eq!(alone.height(), at.height() - 16.0);
            }
            _ => assert_eq!(alone, at),
        }
    }
}

/// There is nothing to show of what differs if finding it took too long.
#[test]
fn pictures_that_were_not_compared_have_no_difference_to_show() {
    let mut both = plans();
    both.compared = None;
    let (file, mut h) = reading_of(SIZE, PLAN, both);
    file.both();
    h.run_ok();
    h.get_by_label("Slider");
    assert!(h.query_by_label("Difference").is_none());
    h.get_by_label("Comparing the two took too long, so what differs isn't marked.");
}

#[test]
fn a_picture_beside_a_copy_that_is_none_leaves_no_choice() {
    let text = b"No picture at all\n";
    let pane = |bytes: &[u8]| Some(Ok(crate::ui_support::pictures::part(bytes)));
    let both = Shown::build(pane(&icon(64, [214, 92, 120])), pane(text));
    let (file, mut h) = reading_of(SIZE, "icons/flower.png", both);
    file.both();
    h.run_ok();
    assert!(h.query_by_label("Side by side").is_none());
    h.get_by_label("icons/flower.png here, a PNG picture, 64 by 64");
    h.get_by_label_contains("No picture at all");
}

/// Whichever way two stills are held against each other, what differs may
/// only be which moment each computer picked, also of one and the same file.
#[test]
fn two_stills_are_said_to_be_picked_by_each_computer() {
    let still = |bytes: &[u8]| Some(Ok(video(Some(bytes), 12_400_000)));
    for alike in [None, Some(Alike::Bytes)] {
        let mut both = Shown::of(still(&plan()), still(&plan_there()));
        both.alike = alike;
        let (file, mut h) = reading_of(SIZE, "docs/tour.mp4", both);
        file.both();
        h.run_ok();
        for way in ["Side by side", "Slider", "Difference"] {
            choose(&mut h, way);
            h.get_by_label_contains("Each computer picks its own, so they can differ");
            let shows = "Nothing differs but how each computer shows it.";
            let said = h.query_by_label(shows).is_some();
            assert_eq!(said, alike.is_some(), "{way}");
        }
    }
}

/// The one another computer sends is made smaller still, which says nothing
/// of how large the two files' pictures are.
#[test]
fn two_stills_are_not_said_to_be_of_other_sizes() {
    let still = |bytes: &[u8]| Some(Ok(video(Some(bytes), 12_400_000)));
    let smaller = {
        let plan = image::load_from_memory(&plan()).unwrap();
        let half = plan.resize(480, 300, image::imageops::FilterType::Triangle);
        let mut bytes = std::io::Cursor::new(Vec::new());
        half.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    };
    let both = Shown::of(still(&plan()), still(&smaller));
    let (file, mut h) = reading_of(SIZE, "docs/tour.mp4", both);
    file.both();
    h.run_ok();
    assert!(h.query_by_label_contains("smaller size").is_none());
}

/// What stands in for a still is as tall as the one beside it.
#[test]
fn a_video_shows_a_still_and_one_without_says_so() {
    let plan = plan();
    let got = |still| Some(Ok(video(still, 12_400_000)));
    let both = Shown::of(got(Some(&plan)), got(None));
    let (file, mut h) = reading_of(SIZE, "docs/tour.mp4", both);
    file.both();
    h.run_ok();
    h.get_by_label("docs/tour.mp4 here, a still from an MP4 video");
    h.get_by_label("This is an MP4 video of 12.4 MB. Desktop Swift Heron sent no still of it.");
}
