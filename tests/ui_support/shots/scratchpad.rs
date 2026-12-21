//! The scratchpad: a received note, the list of notes, the question
//! before one is cleared and a note that holds what doesn't show.
use super::{FakeBackend, shot};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::scratchpad::{Entry, Note};
use std::path::Path;
use std::sync::Arc;

fn with_notes() -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(|s| {
        let sender = &s.peers[0].peer;
        let received = Entry {
            id: uuid::Uuid::from_u128(20),
            sender: Some(sender.name.clone()),
            from: Some(sender.id),
            at_ms: 0,
            note: Note {
                name: "Garden plan".into(),
                text: "Plant mint by the kitchen.\nKeep the south bed for tomatoes.".into(),
            },
        };
        let own = Entry {
            id: uuid::Uuid::from_u128(21),
            sender: None,
            from: None,
            at_ms: 0,
            note: Note {
                name: "Shopping list ❤️".into(),
                text: "Seeds\nTwine".into(),
            },
        };
        s.scratchpad = vec![received, own].into();
    });
    f
}

pub fn all(dir: &Path) {
    shot(dir, "74-scratchpad", with_notes(), |h| {
        h.get_by_label("Scratchpad (2)").click_accesskit();
    });
    shot(dir, "74b-clear-note", with_notes(), |h| {
        h.get_by_label("Scratchpad (2)").click_accesskit();
        h.run_ok();
        h.get_by_label("Clear note").click_accesskit();
    });
    shot(dir, "74c-scratchpad-notes", with_notes(), |h| {
        h.get_by_label("Scratchpad (2)").click_accesskit();
        h.run_ok();
        h.get_by_label("Open note (2)").click_accesskit();
    });
    shot(dir, "74d-scratchpad-hidden", FakeBackend::seeded(), |h| {
        h.get_by_label("Scratchpad").click_accesskit();
        h.run_ok();
        for (name, text) in [
            ("Note name", "Garden plan"),
            ("Note text", "Plant mint\npay\u{200b}load"),
        ] {
            h.get_by_role_and_label(Role::TextInput, name).focus();
            h.run_ok();
            h.get_by_role_and_label(Role::TextInput, name)
                .type_text(text);
            h.run_ok();
        }
    });
}
