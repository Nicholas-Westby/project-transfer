//! A note that a program or another computer writes anew, or that is cleared,
//! while its user has it open.
use super::chains::{click, enter};
use super::scratchpad_versions::{asked, becomes, choose, desk, open, thrice};
use crate::ui_support::a11y::focused_name;
use crate::ui_support::notes::{note, texts};
use egui::accesskit::{Live, Role};
use egui::{Key, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::scratchpad::{Author, Change, Entry};
use project_transfer::ui::{App, Backend};
use uuid::Uuid;

type H = Harness<'static, App>;

#[test]
fn a_note_that_is_replaced_while_it_is_open_shows_what_it_holds_now() {
    let (f, mut h) = open(note(20, None, "Garden plan", "Mint"));
    let anew = |text: &'static str| {
        move |e: &mut Entry| e.write(desk(), texts("Garden plan", text), vec![], 1)
    };
    becomes(&f, &mut h, anew("Basil"));
    h.get_by_label("Desktop Swift Heron replaced this note. Versions shows what changed.");
    let text = |h: &H| {
        let field = h.get_by_role_and_label(Role::TextInput, "Note text");
        field.accesskit_node().value()
    };
    assert_eq!(text(&h).as_deref(), Some("Basil"));
    h.get_by_label("Versions (2)");

    // An edit stays, and is of the same note still.
    enter(&mut h, "Note text", "Mine");
    becomes(&f, &mut h, anew("Sage"));
    h.get_by_label(
        "Desktop Swift Heron replaced this note while you were editing. Save note makes yours \
         the newest, and Versions keeps both.",
    );
    assert_eq!(text(&h).as_deref(), Some("Mine"));
    // Nothing comes back over an edit.
    click(&mut h, "Versions (3)");
    let back = h.get_by_label("Restore version 2");
    assert!(back.accesskit_node().is_disabled());
    click(&mut h, "Close");
    click(&mut h, "Save note");
    let (_, change) = asked(&f);
    let id = Uuid::from_u128(20);
    assert_eq!(
        change,
        Change::Save(Some(id), texts("Garden plan", "Mine"), vec![])
    );
}

#[test]
fn a_draft_of_a_note_that_is_cleared_meanwhile_becomes_a_new_note() {
    let (f, mut h) = open(thrice());
    enter(&mut h, "Note text", "Mine");
    f.update(|s| s.scratchpad = Default::default());
    h.run_ok();
    h.get_by_label("The saved note was cleared. Save this draft as a new note.");
    click(&mut h, "Save note");
    assert!(matches!(asked(&f).1, Change::Save(None, ..)));
}

#[test]
fn a_note_that_loses_its_newest_version_says_so() {
    let mut e = note(20, None, "Beds", "Mint");
    e.write(desk(), texts("Beds", "Basil"), vec![], 1);
    let (f, mut h) = open(e);
    // The computer that wrote it was unpaired.
    becomes(&f, &mut h, |e| assert!(e.forget(Uuid::from_u128(2))));
    h.get_by_label("This note went back to version 1.");
    assert!(h.query_by_label_contains("Versions (").is_none());
}

#[test]
fn the_versions_shut_with_their_note() {
    let (f, mut h) = open(thrice());
    click(&mut h, "Versions (3)");
    f.update(|s| s.scratchpad = Default::default());
    h.run_ok();
    assert!(h.query_by_label("Versions of Beds").is_none());
}

#[test]
fn a_note_that_was_replaced_is_news_in_the_inbox_again() {
    let from = Some((Uuid::from_u128(2), "Desktop Swift Heron"));
    let (f, mut h) = open(note(20, from, "Garden plan", "Mint"));
    // Open, it is seen as it changes.
    becomes(&f, &mut h, |e| {
        e.write(desk(), texts("Garden plan", "Basil"), vec![], 1);
    });
    click(&mut h, "Close");
    assert!(h.query_by_label("Inbox. 1 waiting").is_none());
    becomes(&f, &mut h, |e| {
        e.write(desk(), texts("Garden plan", "Sage"), vec![], 1);
    });
    click(&mut h, "Inbox. 1 waiting");
    h.get_by_label("Desktop Swift Heron replaced “Garden plan”");
    assert_eq!(f.snapshot().scratchpad[0].now.number, 3);
}

/// It is told beside the title, so nothing that is read moves for it, not
/// even where a version that had no others beside it gets a list.
#[test]
fn a_version_that_comes_while_two_others_show_is_told_and_moves_nothing() {
    let mut twice = note(20, None, "Beds", "Mint\nPeas");
    twice.write(Author::Program, texts("Beds", "Basil\nPeas"), vec![], 1);
    for (e, all) in [(twice, 2), (thrice(), 3)] {
        let (f, mut h) = open(e);
        click(&mut h, &format!("Versions ({all})"));
        let places = |h: &H| -> Vec<Rect> {
            let title = h.get_by_role_and_label(Role::Heading, "Versions of Beds");
            let rest = ["Line ", "Wrap lines", "Restore version"];
            let rest = rest.map(|n| h.query_all_by_label_contains(n));
            let all = [title].into_iter().chain(rest.into_iter().flatten());
            all.map(|n| n.rect()).collect()
        };
        let before = places(&h);
        assert!(before.len() > 5, "{before:?}");
        assert!(h.query_by_label_contains("Show new version").is_none());
        becomes(&f, &mut h, |e| {
            e.write(Author::Program, texts("Beds", "Basil\nDill"), vec![], 3);
        });
        let link = format!("Show new version {}", all + 1);
        let news = h.get_by_label(&link);
        assert_eq!(news.accesskit_node().live(), Live::Polite);
        assert_eq!(places(&h), before);
        assert_eq!(focused_name(&h), "Wrap lines");
    }
}

/// It leads to what changed since, and the keyboard goes on from there.
#[test]
fn the_link_to_a_new_version_shows_it_beside_the_one_that_was_read() {
    let (f, mut h) = open(thrice());
    click(&mut h, "Versions (3)");
    let write = |by: Author, text: &str| {
        let note = texts("Beds", text);
        move |e: &mut Entry| e.write(by, note, vec![], 3)
    };
    becomes(&f, &mut h, write(Author::Program, "Basil\nDill"));
    h.get_by_label("Show new version 4");
    // The newest is what it leads to.
    becomes(&f, &mut h, write(desk(), "Basil\nPeas\nChard"));
    h.get_by_label("Show new version 5").focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    assert!(h.query_by_label_contains("Show new version").is_none());
    h.get_by_label("Restore version 3");
    let name = focused_name(&h);
    assert!(
        name.starts_with("Version 5 (newest) · from Desktop"),
        "{name}"
    );
    assert!(name.ends_with("Choose the newer version"), "{name}");
}

/// Its user chooses it from the list, or shuts the versions and opens them.
#[test]
fn a_new_version_is_told_until_its_user_chooses_again() {
    let (f, mut h) = open(thrice());
    click(&mut h, "Versions (3)");
    let write = |e: &mut Entry| e.write(Author::Program, texts("Beds", "Dill"), vec![], 3);
    becomes(&f, &mut h, write);
    h.get_by_label("Show new version 4");
    choose(&mut h, "older", "Version 1 ");
    h.run_ok();
    assert!(h.query_by_label_contains("Show new version").is_none());
    becomes(&f, &mut h, write);
    h.get_by_label("Show new version 5");
    click(&mut h, "Close");
    click(&mut h, "Versions (5)");
    assert!(h.query_by_label_contains("Show new version").is_none());
    h.get_by_label_contains("Version 5 (newest)");
}
