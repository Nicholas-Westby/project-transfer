//! A low window, and what comes into view: the introduction of the
//! proposal sheet scrolls with the items where it would leave them no
//! room, its own buttons stay in the window, and an item that opens shows
//! with its buttons. And at every size, what says that a proposal waits.

use super::proposals::{settle, with};
use crate::ui_support::a11y::{focused, focused_name, name};
use crate::ui_support::proposals;
use crate::ui_support::remote::DESKTOP;
use crate::ui_support::{FakeBackend, NoPicker, SIZE, SMALLEST, build};
use egui::{Key, Pos2, Rect, Shape, accesskit::Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::UiState;
use project_transfer::proposals::State;
use project_transfer::remote_commands;
use project_transfer::ui::App;
use project_transfer::ui::window::draw_buttons;

type H = Harness<'static, App>;

/// Every caution the introduction can have: Desktop Swift Heron may push
/// here, and use Push files for garden-planner. And another one waits.
pub(super) fn cautioned(s: &mut UiState) {
    proposals::ten(s);
    proposals::another(s);
    s.peers[0].peer.allows.may_push_to_me = true;
    let push = remote_commands::push_files(&[DESKTOP], 0);
    s.projects[0].commands.push(push);
}

fn sized(set: fn(&mut UiState), size: [f32; 2]) -> H {
    let mut h = build(with(set), Box::new(NoPicker), size, 1.0, false);
    settle(&mut h);
    h
}

/// How much of the control called `name` shows, from 0 to 1.
pub(super) fn shows(h: &H, name: &str) -> f32 {
    let at = h.get_by_label(name).rect();
    let same = |r: Rect| r.min.distance(at.min) < 0.6 && r.max.distance(at.max) < 0.6;
    h.ctx.viewport(|v| {
        let all = &v.prev_pass.widgets;
        let mut of = all.layer_ids().flat_map(|l| all.get_layer(l));
        let w = of.find(|w| w.enabled && w.sense.is_focusable() && same(w.rect));
        w.map_or(0.0, |w| w.interact_rect.height().max(0.0) / w.rect.height())
    })
}

/// At 200% text the smallest window is 450x300. The introduction left the
/// items ten points there and put the sheet's buttons under the window.
#[test]
fn what_one_accepts_can_be_read_in_a_low_window() {
    for size in [[450.0, 300.0], [550.0, 360.0], [733.0, 480.0]] {
        let mut h = sized(cautioned, size);
        let window = Rect::from_min_size(Pos2::ZERO, size.into());
        for name in ["Decide later", "Reject all"] {
            let at = h.get_by_label(name).rect();
            assert!(window.contains_rect(at), "{size:?}: {name} is at {at:?}");
        }
        let starts = "A program on Desktop Swift Heron proposed this";
        let intro = |h: &H| h.get_by_label_contains(starts).rect();
        let title = focused(&h).expect("the title has the keyboard").rect();
        let before = intro(&h);
        assert!(before.top() > title.bottom(), "{size:?}");
        let room = h.get_by_label("Decide later").rect().top() - title.bottom();
        assert!(room > 110.0, "{size:?}: {room} for the items");
        // Out of their way once the keyboard is on them.
        let accept = "Accept Lint in garden-planner";
        h.get_by_label(accept).focus();
        h.run_ok();
        assert!(intro(&h).top() < before.top(), "{size:?}: it stays");
        assert_eq!(shows(&h, accept), 1.0, "{size:?}");
    }
}

/// The keyboard starts on the title, and the cautions are longer than what
/// shows of them.
#[test]
fn the_cautions_are_read_by_keyboard_in_a_low_window() {
    let mut h = sized(cautioned, [450.0, 300.0]);
    let title = focused_name(&h);
    assert!(title.starts_with("Desktop Swift Heron proposes"), "{title}");
    let later = h.get_by_label("Decide later").rect().top();
    let last = |h: &H| {
        h.get_by_label("Another proposal waits after this one.")
            .rect()
    };
    assert!(last(&h).top() > later, "all of it shows as it is");
    for _ in 0..8 {
        if last(&h).bottom() < later {
            break;
        }
        h.key_press(Key::PageDown);
        h.run_ok();
    }
    assert!(last(&h).bottom() < later, "{:?}", last(&h));
    assert_eq!(focused_name(&h), title);
}

/// What was decided takes no room from the items there either.
#[test]
fn a_low_window_says_what_was_decided_beside_the_buttons() {
    for (size, low) in [([450.0, 300.0], true), (SIZE, false)] {
        let fake = with(proposals::ten);
        let mut h = build(fake.clone(), Box::new(NoPicker), size, 1.0, false);
        settle(&mut h);
        press(&mut h, "Reject Lint in garden-planner");
        fake.update(|s| s.proposals[0].items[0].state = State::Rejected);
        h.run_ok();
        let said = h.get_by_label("You rejected Lint in garden-planner. 8 items still wait.");
        let later = h.get_by_label("Decide later").rect();
        let beside = later.y_range().contains(said.rect().center().y);
        assert_eq!(beside, low, "{size:?}: {:?}", said.rect());
    }
}

/// Whoever decides by mouse would have to scroll before each decision.
#[test]
fn the_next_item_shows_with_its_buttons() {
    let fake = with(proposals::ten);
    let mut h = build(fake.clone(), Box::new(NoPicker), SIZE, 1.0, false);
    settle(&mut h);
    press(&mut h, "Accept Lint in garden-planner");
    fake.update(|s| {
        let command = s.projects[0].commands[0].id;
        s.proposals[0].items[0].state = State::Accepted { command };
    });
    h.run_ok();
    let next = "2. New command: Run tests in garden-planner, Reviewing";
    assert_eq!(focused_name(&h), next);
    for name in [
        next,
        "Reject Run tests in garden-planner",
        "Accept Run tests in garden-planner",
    ] {
        assert_eq!(shows(&h, name), 1.0, "{name}");
    }
}

/// The last one waiting has its Accept after the reply, as Accept all was.
/// The two take somewhat more than the app's own first height.
#[test]
fn the_last_item_shows_with_its_accept_too() {
    let fake = with(|s| {
        proposals::ten(s);
        s.proposals[0].items.truncate(2);
    });
    let size = [SIZE[0], 790.0];
    let mut h = build(fake.clone(), Box::new(NoPicker), size, 1.0, false);
    settle(&mut h);
    press(&mut h, "Reject Lint in garden-planner");
    fake.update(|s| s.proposals[0].items[0].state = State::Rejected);
    h.run_ok();
    let last = "2. New command: Run tests in garden-planner, Reviewing";
    assert_eq!(focused_name(&h), last);
    for name in [last, "Accept"] {
        assert_eq!(shows(&h, name), 1.0, "{name}");
    }
}

fn press(h: &mut H, name: &str) {
    h.get_by_label(name).focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
}

/// The frame drawn round `text`.
fn round(h: &H, text: Rect) -> Rect {
    let boxes = h.output().shapes.iter().filter_map(|s| match &s.shape {
        Shape::Rect(r) if r.rect.contains_rect(text) => Some(r.rect),
        _ => None,
    });
    let least = boxes.min_by(|a, b| a.area().total_cmp(&b.area()));
    least.expect("a frame")
}

/// A sheet's row of buttons has one at each of its ends.
#[test]
fn what_says_that_a_proposal_waits_covers_nothing_of_the_sheet() {
    let sizes = [
        SIZE,
        SMALLEST,
        [733.0, 480.0],
        [550.0, 360.0],
        [450.0, 300.0],
    ];
    let long = "The old laptop beside the seed trays upstairs";
    let each = |size| ["Desktop Swift Heron", long].map(|from| (size, from));
    for (size, from) in sizes.into_iter().flat_map(each) {
        let fake = FakeBackend::seeded();
        let mut h = build(fake.clone(), Box::new(NoPicker), size, 1.0, false);
        draw_buttons(&h.ctx);
        h.get_by_label("Settings").click_accesskit();
        h.run_ok();
        fake.update(|s| {
            proposals::new_one(s);
            s.proposals[0].from_name = from.into();
        });
        h.run_ok();
        // Its text and the frame round that. A screen reader hears whose
        // it is, also where that has no room.
        let starts = format!("{from} proposed a new command.");
        let said = h.get_by_label_contains(&starts);
        let all = name(&said);
        assert!(all.ends_with("It shows once you close this."), "{all}");
        let notice = round(&h, said.rect());
        let screen = h.ctx.content_rect();
        assert!(screen.contains_rect(notice), "{size:?}: {notice}");
        let title = h.get_by_role_and_label(Role::Heading, "Settings").rect();
        assert!(
            title.top() - notice.bottom() > 0.5,
            "{size:?}: {title} under {notice}"
        );
        let of_sheet = ["General", "Tour · Settings", "Cancel", "Save settings"];
        for name in [&of_sheet[..], &["Minimize window"]].concat() {
            let button = h.get_by_label(name).rect();
            assert!(
                !notice.intersects(button),
                "{size:?}: {name} under {notice}"
            );
        }
    }
}
