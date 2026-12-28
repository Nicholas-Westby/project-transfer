//! The scratchpad: a received note, the list of notes, the question
//! before one is cleared and a note that holds what doesn't show.
use super::{FakeBackend, shot, shot_at};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::model::ThemeChoice;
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
            files: vec![],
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
            files: vec![],
            note: Note {
                name: "Shopping list ❤️".into(),
                text: "Seeds\nTwine".into(),
            },
        };
        s.scratchpad = vec![received, own].into();
    });
    f
}

/// A note longer than any window shows at once, with a link in it.
fn with_long_note() -> Arc<FakeBackend> {
    let f = with_notes();
    f.update(|s| {
        let mut notes = s.scratchpad.to_vec();
        let week = |n| {
            format!(
                "Week {n}\nWater the south bed every second evening, and the pots by the kitchen \
                 door every morning while it is dry.\n- Tie up the tomatoes\n- Weed between the \
                 rows before the seedlings come up, or they are hard to tell apart\n\n"
            )
        };
        let weeks: String = (1..=12).map(week).collect();
        notes[0].note.text = format!("Plan: https://garden.example/south-bed\n\n{weeks}");
        s.scratchpad = notes.into();
    });
    f
}

/// A note with `count` links besides one cut short and one that isn't the
/// place it looks like.
fn with_links(count: usize) -> Arc<FakeBackend> {
    let f = with_notes();
    f.update(|s| {
        let mut notes = s.scratchpad.to_vec();
        let long = "catalogue/vegetables/tomatoes/heirloom/".repeat(4);
        let more = |n| format!("Bed {n}: https://beds.example/{n}\n");
        let more: String = (1..=count).map(more).collect();
        notes[0].note.text = format!(
            "Seeds: https://seeds.example/{long}?sort=price&in-stock=yes\n\
             Pay at https://p\u{430}y.example/garden (ask Marcus first).\n{more}"
        );
        s.scratchpad = notes.into();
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
    shot(dir, "74b-clear-all-notes", with_notes(), |h| {
        h.get_by_label("Scratchpad (2)").click_accesskit();
        h.run_ok();
        h.get_by_label("Clear all notes").click_accesskit();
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
    let open = |h: &mut egui_kittest::Harness<'static, project_transfer::ui::App>| {
        h.get_by_label("Scratchpad (2)").click_accesskit();
    };
    shot(dir, "74e-scratchpad-long", with_long_note(), open);
    for (tag, size) in [
        ("733x480", [733.0, 480.0]),
        ("600x400", [600.0, 400.0]),
        ("550x360", [550.0, 360.0]),
    ] {
        let name = format!("74f-scratchpad-long-{tag}");
        shot_at(dir, &name, with_long_note(), size, open);
    }
    shot(dir, "74g-scratchpad-links", with_links(1), open);
    let light = with_links(1);
    light.update(|s| s.me.theme = ThemeChoice::Light);
    shot(dir, "74g-scratchpad-links-light", light, open);
    let every = |h: &mut egui_kittest::Harness<'static, project_transfer::ui::App>| {
        open(h);
        h.run_ok();
        h.get_by_label("All links (12)").click_accesskit();
    };
    shot(dir, "74h-scratchpad-all-links", with_links(10), every);
    shot_at(
        dir,
        "74h-scratchpad-all-links-733x480",
        with_links(10),
        [733.0, 480.0],
        every,
    );
}

/// A note that came with a folder and a file, their list open.
pub fn files(dir: &Path) {
    use project_transfer::scratchpad::files::Attached;
    let f = with_notes();
    f.update(|s| {
        let one = |name: &str, folder, files, bytes| Attached {
            name: name.into(),
            path: Path::new("/Users/jdoe/Pictures").join(name),
            folder,
            bytes: Some(bytes),
            files: Some(files),
            kept: None,
        };
        let mut notes = s.scratchpad.to_vec();
        notes[0].files = vec![
            one("South bed photos", true, 12, 48_000_000),
            one("planting-plan.pdf", false, 1, 312_000),
        ];
        s.scratchpad = notes.into();
    });
    shot(dir, "39n-scratchpad-files", f, |h| {
        h.get_by_label_contains("Scratchpad (").click();
        h.run_ok();
        h.get_by_label("Files (2)").click();
    });
}

/// The lowest window, where the row over the note has the least room.
pub fn low(dir: &Path) {
    super::shot_at(
        dir,
        "39m-scratchpad-low",
        with_long_note(),
        [600., 400.],
        |h| {
            h.get_by_label_contains("Scratchpad (").click();
        },
    );
}
