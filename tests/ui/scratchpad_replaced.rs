//! A note that is replaced under its user's hands: what they are told, where
//! their keyboard is and what a click takes that was on its way.
use super::chains::{click, enter};
use super::scratchpad_versions::{asked, becomes, desk, open, thrice};
use crate::ui_support::a11y::focused_name;
use crate::ui_support::notes::{note, texts};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui::{Event, Modifiers, OutputCommand, PointerButton, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::scratchpad::{Author, Change, Done, Entry};
use project_transfer::ui::App;
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

type H = Harness<'static, App>;

const EDITED: &str = "Desktop Swift Heron replaced this note while you were editing. Save note \
                      makes yours the newest, and Versions keeps both.";

/// The other computer has the open note hold `text` from now on.
fn replaces(f: &FakeBackend, h: &mut H, text: &str) {
    let note = texts("Garden plan", text);
    becomes(f, h, |e| e.write(desk(), note, vec![], 1));
}

fn text(h: &H) -> String {
    let field = h.get_by_role_and_label(Role::TextInput, "Note text");
    field.accesskit_node().value().unwrap_or_default()
}

/// What the last frame copied or opened.
fn taken(h: &H) -> Vec<String> {
    let all = h.output().platform_output.commands.iter();
    all.filter_map(|c| match c {
        OutputCommand::CopyText(text) => Some(text.clone()),
        OutputCommand::OpenUrl(url) => Some(url.url.clone()),
        _ => None,
    })
    .collect()
}

/// To save goes over what the other computer wrote, so it is told for as long
/// as there is something to save.
#[test]
fn the_word_of_a_replacement_stays_as_long_as_the_edit() {
    for save in [false, true] {
        let (f, mut h) = open(note(20, None, "Garden plan", "Mint"));
        enter(&mut h, "Note text", "Mine");
        replaces(&f, &mut h, "Sage");
        h.get_by_label(EDITED);
        for key in ["x", "y"] {
            h.get_by_role_and_label(Role::TextInput, "Note text")
                .type_text(key);
            h.run_ok();
            h.get_by_label(EDITED);
        }
        if !save {
            click(&mut h, "Discard edits");
            assert_eq!(text(&h), "Sage");
        } else {
            click(&mut h, "Save note");
            let (job, _) = asked(&f);
            f.update(|s| {
                let e = &mut Arc::make_mut(&mut s.scratchpad)[0];
                e.write(Author::User, texts("Garden plan", "Minexy"), vec![], 2);
                s.scratch_result = Some((job, Ok(Done::Saved(e.id, 3))));
            });
            h.run_ok();
            h.get_by_label("Note saved.");
        }
        assert!(h.query_by_label(EDITED).is_none());
    }
}

/// What came of the last thing asked for isn't lost over it.
#[test]
fn an_answer_and_a_replacement_at_once_are_both_told() {
    let told = "Desktop Swift Heron replaced this note. Versions shows what changed.";
    for (answer, said) in [
        (
            Err("Delivery was not confirmed."),
            "Delivery was not confirmed.",
        ),
        (Ok(()), "Copy delivered."),
    ] {
        let (f, mut h) = open(note(20, None, "Garden plan", "Mint"));
        click(&mut h, "Send copy");
        let (job, _) = asked(&f);
        replaces(&f, &mut h, "Sage");
        h.get_by_label("Waiting for confirmation…");
        let answer = answer.map(|()| Done::Sent(Uuid::nil(), 0));
        f.update(|s| s.scratch_result = Some((job, answer.map_err(String::from))));
        h.run_ok();
        h.get_by_label(&format!("{said} {told}"));
        assert_eq!(text(&h), "Sage");
    }
    // It was replaced again before the window heard that it is saved.
    let (f, mut h) = open(note(20, None, "Garden plan", "Mint"));
    enter(&mut h, "Note text", "Mine");
    click(&mut h, "Save note");
    let (job, _) = asked(&f);
    becomes(&f, &mut h, |e| {
        e.write(Author::User, texts("Garden plan", "Mine"), vec![], 1);
        e.write(desk(), texts("Garden plan", "Sage"), vec![], 2);
    });
    let id = Uuid::from_u128(20);
    f.update(|s| s.scratch_result = Some((job, Ok(Done::Saved(id, 2)))));
    h.run_ok();
    h.get_by_label(&format!("Note saved. {told}"));
    assert_eq!(text(&h), "Sage");
}

/// Who reads by keyboard goes on where they were. What they had selected is
/// gone, and so is what there was to undo.
#[test]
fn the_keyboard_stays_in_a_note_that_is_replaced() {
    let (f, mut h) = open(note(20, None, "Garden plan", "Mint and basil"));
    h.get_by_role_and_label(Role::TextInput, "Note text")
        .focus();
    h.run_ok();
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    h.run_ok();
    replaces(&f, &mut h, "Sage and thyme");
    assert_eq!(focused_name(&h), "Note text");
    h.event(Event::Copy);
    h.step();
    assert_eq!(taken(&h), [""; 0], "nothing is selected");
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::Z);
    h.run_ok();
    assert_eq!(text(&h), "Sage and thyme");
    // Cleared, it leaves an empty one to write in.
    f.update(|s| s.scratchpad = Default::default());
    h.run_ok();
    assert_eq!(
        (focused_name(&h).as_str(), &text(&h)[..]),
        ("Note text", "")
    );
}

fn pointer(h: &mut H, at: Rect, pressed: bool) {
    h.event(Event::PointerButton {
        pos: at.center(),
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    });
}

/// The other computer chose the moment, and what it wrote nobody has read: a
/// command to paste, or an address.
#[test]
fn a_click_as_the_note_is_replaced_takes_nothing_of_the_new_one() {
    let from = Some((Uuid::from_u128(2), "Desktop Swift Heron"));
    let (old, new) = ("https://a.example/plan", "https://b.example/plan");
    for (name, then) in [("Copy text", new), (old, new), ("Send copy", "")] {
        let (f, mut h) = open(note(20, from, "Garden plan", old));
        let find = |h: &H, name: &str| {
            let all = h.query_all_by_label(name);
            let mut all = all.filter(|n| n.accesskit_node().role() != Role::TextInput);
            all.next().unwrap().rect()
        };
        let at = find(&h, name);
        h.event(Event::PointerMoved(at.center()));
        h.run_ok();
        pointer(&mut h, at, true);
        h.step();
        let note = texts("Garden plan", new);
        f.update(|s| {
            Arc::make_mut(&mut s.scratchpad)[0].write(desk(), note, vec![], 1);
        });
        pointer(&mut h, at, false);
        h.step();
        assert_eq!(taken(&h), [""; 0], "{name}");
        assert!(f.actions().is_empty(), "{name}: {:?}", f.actions());
        // Read, it is taken like any other.
        std::thread::sleep(Duration::from_millis(1100));
        h.step();
        let at = find(&h, if name == old { new } else { name });
        pointer(&mut h, at, true);
        h.step();
        pointer(&mut h, at, false);
        h.step();
        match then {
            "" => assert!(matches!(asked(&f).1, Change::Send(..))),
            then => assert_eq!(taken(&h), [then], "{name}"),
        }
    }
}

/// The question was about what showed then.
#[test]
fn a_note_is_cleared_as_the_version_that_shows() {
    let (f, mut h) = open(thrice());
    click(&mut h, "Clear note");
    click(&mut h, "Confirm clear");
    assert_eq!(asked(&f).1, Change::Clear(Uuid::from_u128(20), 3));
}

/// It was files alone, and they made room for newer ones.
#[test]
fn a_version_of_which_nothing_is_left_is_not_restored() {
    let mut e: Entry = note(20, None, "Beds", "");
    e.write(desk(), texts("Beds", "Basil"), vec![], 1);
    Arc::make_mut(&mut e.earlier[0]).files_gone = true;
    let f = FakeBackend::seeded();
    f.update(|s| s.scratchpad = vec![e].into());
    let mut h = ui_harness(f);
    click(&mut h, "Scratchpad (1)");
    click(&mut h, "Versions (2)");
    let back = h.get_by_label("Restore version 1");
    assert!(back.accesskit_node().is_disabled());
}
