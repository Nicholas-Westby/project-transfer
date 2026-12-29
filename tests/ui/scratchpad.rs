//! The scratchpad's sheet: what it saves and sends is what it shows.
use super::chains::{click, enter};
use crate::ui_support::notes::{note, texts};
use crate::ui_support::{FakeBackend, ui_harness, with_older_pairing};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::scratchpad::{Author, Change, Done, Entry, Note};
use project_transfer::ui::Backend;

#[test]
fn save_send_and_clear_use_the_visible_note() {
    let f = FakeBackend::seeded();
    let mut h = ui_harness(f.clone());
    click(&mut h, "Scratchpad");
    enter(&mut h, "Note name", "Garden");
    enter(&mut h, "Note text", "Plant mint");
    click(&mut h, "Save note");
    let note = Note {
        name: "Garden".into(),
        text: "Plant mint".into(),
    };
    let [Action::Scratchpad(request, Change::Save(None, saved, _))] = &f.actions()[..] else {
        panic!("{:?}", f.actions())
    };
    assert_eq!(saved, &note);
    let id = uuid::Uuid::from_u128(5);
    f.update(|s| {
        s.scratchpad = vec![entry(5, None, "Garden")].into();
        s.scratch_result = Some((*request, Ok(Done::Saved(id, 1))));
    });
    h.run_ok();
    click(&mut h, "Send copy");
    let Some(Action::Scratchpad(job, Change::Send(peer, sent, _))) = f.actions().last().cloned()
    else {
        panic!("missing send")
    };
    assert_eq!(Some(peer), f.snapshot().selected_peer);
    assert_eq!(sent, note);
    f.update(|s| s.scratch_result = Some((job, Ok(Done::Sent(id, 0)))));
    h.run_ok();
    h.get_by_label("Copy delivered.");
    click(&mut h, "Clear note");
    click(&mut h, "Confirm clear");
    assert!(
        matches!(f.actions().last(), Some(Action::Scratchpad(_, Change::Clear(key, _))) if *key==id)
    );
}

#[test]
fn scratchpad_and_pending_requests_fit_together_at_high_zoom() {
    use crate::ui_support::{NoPicker, build, proposals};
    use project_transfer::notifications::{Kind, Notification, Received};
    let f = FakeBackend::seeded();
    f.update(|s| {
        proposals::new_one(s);
        s.notifications = vec![Received {
            id: uuid::Uuid::new_v4(),
            name: s.peers[0].peer.name.clone(),
            from: s.peers[0].peer.id,
            at_ms: 0,
            note: Notification {
                kind: Kind::Urgent,
                subject: "Ready".into(),
                message: "Ready to review.".into(),
            },
        }]
        .into();
    });
    let mut h = build(f, Box::new(NoPicker), [450., 300.], 1., false);
    h.get_by_label("Decide later").click_accesskit();
    h.run_ok();
    for name in ["Scratchpad", "Inbox. 2 · Urgent"] {
        let rect = h.get_by_label(name).rect();
        assert!(
            rect.right() <= 450. && rect.bottom() <= 300.,
            "{name} at {rect:?}"
        );
    }
}

fn entry(n: u128, sender: Option<&str>, name: &str) -> Entry {
    let sender = sender.map(|name| (uuid::Uuid::from_u128(7), name));
    note(n, sender, name, "Plant mint")
}

#[test]
fn a_character_that_does_not_show_is_named_and_one_button_takes_it_out() {
    let f = FakeBackend::seeded();
    let mut h = ui_harness(f.clone());
    click(&mut h, "Scratchpad");
    enter(&mut h, "Note name", "Garden");
    // The field draws nothing for the zero-width space, so the note reads
    // "payload" and a copy of it would not be that.
    enter(&mut h, "Note text", "Plant mint\npay\u{200b}load");
    h.get_by_label("Line 2 of the note has a character that doesn't show, U+200B. Remove it.");
    for held in ["Save note", "Send copy"] {
        assert!(
            h.get_by_label(held).accesskit_node().is_disabled(),
            "{held}"
        );
    }
    click(&mut h, "Remove hidden characters");
    assert!(h.query_by_label("Remove hidden characters").is_none());
    let save = h.get_by_label("Save note");
    assert!(save.accesskit_node().is_focused(), "the button has gone");
    click(&mut h, "Save note");
    let [Action::Scratchpad(_, Change::Save(None, saved, _))] = &f.actions()[..] else {
        panic!("{:?}", f.actions())
    };
    assert_eq!(saved.text, "Plant mint\npayload");
}

#[test]
fn only_a_note_from_another_computer_reads_as_one_whatever_either_is_called() {
    let f = FakeBackend::seeded();
    f.update(|s| {
        // Another computer chose both of these: the note's name, and a
        // name of its own that reads as this computer's.
        let padded = entry(1, Some("Desktop Swift Heron"), "Seeds · This computer");
        let renamed = entry(2, Some("This computer"), "Wi-Fi password");
        s.scratchpad = vec![padded, renamed, entry(3, None, "Shopping list")].into();
    });
    let mut h = ui_harness(f);
    click(&mut h, "Scratchpad (3)");
    click(&mut h, "Open note (3)");
    h.get_by_label("From Desktop Swift Heron · Seeds · This computer");
    h.get_by_label("From This computer · Wi-Fi password");
    h.get_by_label("Shopping list");
}

#[test]
fn the_keyboard_follows_a_button_that_gives_way_to_others() {
    let f = FakeBackend::seeded();
    f.update(|s| s.scratchpad = vec![entry(3, None, "Shopping list")].into());
    let mut h = ui_harness(f.clone());
    let focused = |h: &egui_kittest::Harness<'static, project_transfer::ui::App>, name: &str| {
        let mut named = h.get_all_by_label(name);
        let on = named.any(|n| n.accesskit_node().is_focused());
        assert!(on, "the keyboard is not on {name}");
    };
    click(&mut h, "Scratchpad (1)");
    // Pressing Clear note puts two buttons in its place. Without the
    // keyboard on one of them, the next Tab starts at the top of the sheet.
    h.get_by_label("Clear note").focus();
    h.run_ok();
    h.key_press(egui::Key::Enter);
    h.run_ok();
    focused(&h, "Keep note");
    let asked = h.get_by_label_contains("Clear this note on this computer?");
    assert_eq!(asked.accesskit_node().live(), egui::accesskit::Live::Polite);
    h.key_press(egui::Key::Enter);
    h.run_ok();
    focused(&h, "Clear note");
    click(&mut h, "Clear note");
    click(&mut h, "Confirm clear");
    let Some(Action::Scratchpad(job, Change::Clear(..))) = f.actions().last().cloned() else {
        panic!("{:?}", f.actions())
    };
    f.update(|s| {
        s.scratchpad = Default::default();
        s.scratch_result = Some((job, Ok(Done::Cleared)));
    });
    h.run_ok();
    focused(&h, "Note name");
    // A draft that was never saved has nothing to clear: Discard edits
    // drops it.
    enter(&mut h, "Note name", "Garden");
    assert!(h.get_by_label("Clear note").accesskit_node().is_disabled());
    click(&mut h, "Discard edits");
    focused(&h, "Note name");
}

#[test]
fn with_every_computer_to_pair_again_the_sheet_says_so_in_place_of_an_empty_list() {
    let f = FakeBackend::seeded();
    f.update(|s| {
        with_older_pairing(s);
        s.peers = s
            .peers
            .iter()
            .filter(|p| p.peer.must_pair_again())
            .cloned()
            .collect();
    });
    assert!(!f.snapshot().peers.is_empty());
    let mut h = ui_harness(f);
    click(&mut h, "Scratchpad");
    h.get_by_label_contains("To send a copy, pair a computer again first.");
    assert!(h.query_by_label("Send copy").is_none());
    assert!(h.query_by_label("Choose a computer").is_none());
}

#[test]
fn unpairing_says_that_the_notes_that_computer_sent_are_cleared() {
    let f = FakeBackend::seeded();
    let mut h = ui_harness(f.clone());
    let unpair = |h: &mut egui_kittest::Harness<'static, project_transfer::ui::App>| {
        crate::ui_support::open_computers(h);
        let first = crate::ui_support::buttons(h, "Unpair").next().unwrap();
        first.click();
        h.run();
    };
    unpair(&mut h);
    let plain = "Neither computer can push or pull until you pair them again, which needs both \
                 screens and a new code. Files on Desktop Swift Heron are not touched.";
    h.get_by_label(plain);
    click(&mut h, "Cancel");
    click(&mut h, "Close");
    f.update(|s| {
        let from = Some((s.peers[0].peer.id, "Desktop Swift Heron"));
        let sent = note(1, from, "Seeds", "Mint");
        s.scratchpad = vec![sent, entry(2, None, "Shopping list")].into();
    });
    h.run();
    unpair(&mut h);
    let cleared = format!("{plain} The scratchpad note it sent is cleared.");
    h.get_by_label(&cleared);
    // One that was edited here stays, without what that computer wrote.
    f.update(|s| {
        let from = Some((s.peers[0].peer.id, "Desktop Swift Heron"));
        let mut edited = note(3, from, "Beds", "Mint");
        edited.write(Author::User, texts("Beds", "Basil"), vec![], 1);
        std::sync::Arc::make_mut(&mut s.scratchpad).push(edited);
    });
    h.run();
    h.get_by_label(&format!("{cleared} Its versions of 1 other note go too."));
}

#[test]
fn clear_all_requires_a_clean_draft_and_a_second_choice() {
    let f = FakeBackend::seeded();
    let notes = vec![entry(1, None, "Seeds"), entry(2, Some("Desktop"), "Mint")];
    f.update(|s| s.scratchpad = notes.clone().into());
    let mut h = ui_harness(f.clone());
    click(&mut h, "Scratchpad (2)");
    click(&mut h, "Clear all notes");
    assert!(h.get_by_label("Keep notes").accesskit_node().is_focused());
    h.get_by_label_contains("Clear all 2 notes on this computer?");
    h.key_press(egui::Key::Enter);
    h.run_ok();
    assert!(
        h.get_by_label("Clear all notes")
            .accesskit_node()
            .is_focused()
    );
    click(&mut h, "Clear all notes");
    enter(&mut h, "Note text", "Draft");
    assert!(h.query_by_label("Confirm clear all").is_none());
    assert!(h.query_by_label("Clear all notes").is_none());
    click(&mut h, "Discard edits");
    click(&mut h, "Clear all notes");
    assert!(f.actions().is_empty());
    click(&mut h, "Confirm clear all");
    let [Action::Scratchpad(job, Change::ClearAll(shown))] = &f.actions()[..] else {
        panic!("{:?}", f.actions())
    };
    assert_eq!(shown.as_ref(), &notes);
    f.update(|s| {
        s.scratchpad = Default::default();
        s.scratch_result = Some((*job, Ok(Done::Cleared)));
    });
    h.run_ok();
    h.get_by_label("All notes cleared.");
    assert!(
        h.get_all_by_label("Note name")
            .any(|n| n.accesskit_node().is_focused())
    );
    assert!(h.query_by_label("Clear all notes").is_none());
}
