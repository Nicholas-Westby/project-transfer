//! The scratchpad's sheet follows the window: a note's text gets the room
//! there is, and in a usual window nothing but the text scrolls.

use super::chains::{click, enter};
use crate::ui_support::a11y::upright_bars;
use crate::ui_support::notes::note;
use crate::ui_support::{FakeBackend, NoPicker, SIZE, SMALLEST, build};
use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::model::TextSize;
use project_transfer::scratchpad::{Done, Entry, MAX_BYTES};
use project_transfer::ui::App;
use std::sync::Arc;

type H = Harness<'static, App>;

/// The smallest window with text at 150%.
const LOW: [f32; 2] = [600.0, 400.0];

/// A note as long as one may be, received from the first computer.
fn long() -> Entry {
    let line = "Water the tomatoes every second evening.\n";
    let text = line.repeat(MAX_BYTES / line.len());
    received(&text)
}

fn received(text: &str) -> Entry {
    let from = Some((uuid::Uuid::from_u128(2), "Desktop Swift Heron"));
    note(20, from, "Garden plan", text)
}

/// The scratchpad open on `note` in a window `size` points large.
fn open(size: [f32; 2], note: Entry) -> (Arc<FakeBackend>, H) {
    let f = FakeBackend::seeded();
    f.update(|s| s.scratchpad = vec![note].into());
    let mut h = build(f.clone(), Box::new(NoPicker), size, 1.0, false);
    click(&mut h, "Scratchpad (1)");
    (f, h)
}

/// What shows of the field for the note's text.
fn field(h: &mut H) -> Rect {
    h.get_by_role_and_label(Role::TextInput, "Note text")
        .focus();
    h.run_ok();
    let id = h.ctx.memory(|m| m.focused()).expect("the text's field");
    let r = h.ctx.read_response(id).expect("it is drawn");
    r.interact_rect
}

#[test]
fn a_note_gets_most_of_the_window_and_more_of_a_larger_one() {
    // An empty-looking note gets it too: the sheet keeps its size as the
    // note grows, and a click anywhere in it starts typing.
    let (_, mut h) = open(SIZE, received("Seeds"));
    let usual = field(&mut h);
    assert!(usual.width() >= 0.85 * SIZE[0], "{usual:?}");
    assert!(usual.height() >= 0.45 * SIZE[1], "{usual:?}");
    let (_, mut h) = open([SIZE[0] + 600.0, SIZE[1] + 400.0], received("Seeds"));
    let large = field(&mut h);
    let more = large.size() - usual.size();
    assert!(more.x >= 590.0 && more.y >= 360.0, "{usual:?}, {large:?}");
    let (_, mut h) = open(SMALLEST, received("Seeds"));
    let small = field(&mut h);
    assert!(small.height() >= SMALLEST[1] / 3.0, "{small:?}");
}

/// One bar goes up and down, and it is the text's own.
fn only_the_text_scrolls(h: &mut H, state: &str) {
    let bars = upright_bars(h);
    assert_eq!(bars.len(), 1, "{state}: {bars:?}");
    let text = h.get_by_role_and_label(Role::TextInput, "Note text").rect();
    // Beside the text, not at the edge of the sheet's own body.
    assert!(bars[0].left() >= text.right() - 1.0, "{state}: {bars:?}");
}

#[test]
fn nothing_but_a_long_note_scrolls_whatever_else_the_sheet_says() {
    for size in [SIZE, SMALLEST, LOW] {
        let (f, mut h) = open(size, long());
        only_the_text_scrolls(&mut h, "as opened");
        click(&mut h, "Clear note");
        h.get_by_label("Confirm clear");
        only_the_text_scrolls(&mut h, "asking before it clears");
        click(&mut h, "Keep note");
        click(&mut h, "Send copy");
        h.get_by_label("Waiting for confirmation…");
        only_the_text_scrolls(&mut h, "sending");
        let Some(Action::Scratchpad(job, _)) = f.actions().last().cloned() else {
            panic!("{:?}", f.actions())
        };
        let why = "The other computer's version of Project Transfer doesn't take this note. \
                   Update both computers and try again.";
        f.update(|s| s.scratch_result = Some((job, Err(why.into()))));
        h.run_ok();
        h.get_by_label(why);
        only_the_text_scrolls(&mut h, "not sent");
        enter(&mut h, "Note name", "Garden\u{200b}");
        h.get_by_label("Remove hidden characters");
        only_the_text_scrolls(&mut h, "with a hidden character");
    }
}

#[test]
fn nothing_scrolls_with_a_short_note() {
    for size in [SIZE, SMALLEST] {
        let (_, h) = open(size, received("Seeds\nTwine"));
        assert_eq!(upright_bars(&h), [], "{size:?}");
    }
}

#[test]
fn with_larger_text_the_note_still_shows_several_lines() {
    for percent in [150, 200] {
        let (f, mut h) = open(SIZE, long());
        f.update(|s| s.me.text_size = TextSize(percent));
        h.run_ok();
        let shows = field(&mut h);
        // Four lines of text, some 17 points each.
        assert!(shows.height() >= 68.0, "{percent}%: {shows:?}");
        if percent == 150 {
            only_the_text_scrolls(&mut h, "at 150%");
        }
    }
}

/// A long note with this many links in it.
fn linking(links: usize) -> Entry {
    let link = |n| format!("Bed {n}: https://beds.example/{n}\n");
    let links: String = (1..=links).map(link).collect();
    let line = "Water the tomatoes every second evening.\n";
    received(&(links + &line.repeat(60)))
}

/// Text at 150% in the smallest window and in ones a little larger, and at
/// 200% in a narrow one: what can be done with the note is in sight all the
/// same, with links in it or without, named or not, and only the note
/// scrolls.
#[test]
fn with_larger_text_in_the_smallest_window_every_button_shows() {
    for size in [LOW, [600.0, 460.0], [733.0, 480.0], [450.0, 480.0]] {
        for links in [0, 1, 5] {
            let (_, mut h) = open(size, linking(links));
            let all = format!("All links ({links})");
            let mut names = vec!["Save note", "Clear note", "Send copy"];
            names.extend((links > 0).then_some(all.as_str()));
            for (end, named) in [("Close", true), ("Discard and close", false)] {
                let state = format!("{links} links at {size:?}, named: {named}");
                if !named {
                    enter(&mut h, "Note name", " ");
                    names.push("Give the note a name.");
                }
                only_the_text_scrolls(&mut h, &state);
                let end = h.get_by_label(end).rect();
                for name in &names {
                    let at = h.get_by_label(name).rect();
                    assert!(at.bottom() <= end.top(), "{state}, {name}: {at:?}");
                }
                let shows = field(&mut h);
                assert!(shows.height() >= 2.0 * 17.0, "{state}: {shows:?}");
            }
        }
    }
}

#[test]
fn saving_a_note_moves_nothing_on_the_sheet() {
    let (f, mut h) = open(SIZE, received("Seeds"));
    let places = |h: &H| {
        let text = h.get_by_role_and_label(Role::TextInput, "Note text");
        [text.rect(), h.get_by_label("Copy text").rect()]
    };
    let before = places(&h);
    enter(&mut h, "Note text", "Seeds and twine");
    assert_eq!(places(&h), before, "typed");
    click(&mut h, "Save note");
    h.get_by_label("Waiting for confirmation…");
    assert_eq!(places(&h), before, "waiting");
    let Some(Action::Scratchpad(job, _)) = f.actions().last().cloned() else {
        panic!("{:?}", f.actions())
    };
    let id = uuid::Uuid::from_u128(20);
    f.update(|s| {
        s.scratchpad = vec![received("Seeds and twine")].into();
        s.scratch_result = Some((job, Ok(Done::Saved(id, 1))));
    });
    h.run_ok();
    h.get_by_label("Note saved.");
    assert_eq!(places(&h), before, "saved");
}

/// Two clicks at `pos` as quick as a double-click, each press and release
/// in a frame of its own, so the second meets what the first put there.
/// `each` looks at every frame.
pub fn double_click(h: &mut H, pos: Pos2, mut each: impl FnMut(&H)) {
    let mut now = h.ctx.input(|i| i.time) + 1.0;
    for pressed in [true, false, true, false] {
        h.input_mut().events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        for _ in 0..2 {
            now += 0.03;
            h.input_mut().time = Some(now);
            h.step();
            each(h);
        }
    }
    h.input_mut().time = None;
    h.run_ok();
}

#[test]
fn a_double_click_on_clear_note_asks_and_clears_nothing() {
    for percent in [100, 150, 200] {
        let (f, mut h) = open(SIZE, received("Seeds"));
        f.update(|s| s.me.text_size = TextSize(percent));
        h.run_ok();
        // In sight, where the sheet scrolls.
        h.get_by_label("Clear note").focus();
        h.run_ok();
        let clear = h.get_by_label("Clear note").rect();
        // The end of it that Confirm clear takes the place of.
        let at = pos2(clear.left() + 5.0, clear.center().y);
        double_click(&mut h, at, |_| ());
        assert!(f.actions().is_empty(), "{percent}%: {:?}", f.actions());
        h.get_by_label("Confirm clear");
    }
}

#[test]
fn no_frame_shows_the_sheet_half_laid_out() {
    let (_, mut h) = open(SIZE, received("Seeds"));
    let places = |h: &H| {
        let text = h.get_by_role_and_label(Role::TextInput, "Note text").rect();
        let confirm = h.query_by_label("Confirm clear").map(|n| n.rect());
        (text, confirm)
    };
    h.get_by_label("Clear note").click_accesskit();
    let mut frames = Vec::new();
    for _ in 0..6 {
        h.step();
        frames.push(places(&h));
    }
    frames.retain(|(_, confirm)| confirm.is_some());
    assert!(frames.len() > 3, "{frames:?}");
    assert!(frames.iter().all(|f| *f == frames[0]), "{frames:#?}");
}

/// An edit makes the note this computer's own, whatever the window's height.
#[test]
fn a_note_that_was_edited_names_no_sender() {
    for size in [LOW, SIZE] {
        let (_, mut h) = open(size, received("Seeds"));
        let from = |h: &H| {
            h.query_by_label("Received from Desktop Swift Heron")
                .is_some()
        };
        assert!(from(&h), "{size:?}");
        enter(&mut h, "Note text", "Seeds and twine");
        assert!(!from(&h), "{size:?}: beside its user's own words");
        click(&mut h, "Discard edits");
        assert!(from(&h), "{size:?}");
    }
}

#[test]
fn a_computers_name_is_not_broken_to_fit_beside_the_buttons() {
    let (f, mut h) = open(SIZE, received("Seeds"));
    f.update(|s| s.me.text_size = TextSize(200));
    h.run_ok();
    let from = h.get_by_label("Received from Desktop Swift Heron").rect();
    let new = h.get_by_label("New note").rect();
    // One line of text, under the buttons it has no room beside.
    assert!(
        from.height() < 24.0 && from.top() >= new.bottom(),
        "{from:?}"
    );
    let to = h.get_by_label("To Desktop Swift Heron").rect();
    let clear = h.get_by_label("Clear note").rect();
    assert!(to.top() >= clear.bottom() && to.width() > 150.0, "{to:?}");
}
