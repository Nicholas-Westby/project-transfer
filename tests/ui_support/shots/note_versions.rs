//! Two versions of a note side by side: what changed from one to the other,
//! the list they are chosen from, versions whose names or files differ, and one
//! that comes while two others show.
use super::{FakeBackend, SIZE, shot, shot_at};
use crate::ui_support::notes::{note, texts};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::model::ThemeChoice;
use project_transfer::scratchpad::files::Attached;
use project_transfer::scratchpad::{Author, Entry};
use project_transfer::transfer::projects::now_ms;
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;

const FIRST: &str = "Watering plan

South bed: every second evening, 20 liters.
Pots by the kitchen door: every morning while it is dry, and once more in the evening on hot days.
Greenhouse: the drip line runs from 6:00 to 6:20.

Open questions
- Who waters on weekends?
- Does the rain barrel still leak?
";

fn second() -> String {
    FIRST
        .replace("20 liters", "15 liters")
        .replace("once more in the evening", "again at noon")
        .replace("- Who waters on weekends?\n", "")
}

/// A note that another computer sent, was edited here, and was sent anew
/// `minutes` ago.
fn thrice() -> Entry {
    let ago = |minutes: i64| now_ms() - minutes * 60_000;
    let by = Some((uuid::Uuid::from_u128(2), "Desktop Swift Heron"));
    let mut e = note(20, by, "Watering plan", FIRST);
    e.now.at_ms = ago(95);
    let first = e.now.by.clone();
    let mine = FIRST.replace("20 liters", "25 liters");
    e.write(Author::User, texts("Watering plan", &mine), vec![], ago(60));
    e.write(first, texts("Watering plan", &second()), vec![], ago(4));
    e
}

fn of(e: Entry) -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(|s| {
        let own = note(21, None, "Shopping list", "Seeds\nTwine");
        s.scratchpad = vec![e, own].into();
    });
    f
}

type H = Harness<'static, App>;

fn open(h: &mut H) {
    h.get_by_label_contains("Scratchpad (").click();
    h.run_ok();
    h.get_by_label_contains("Versions (").click_accesskit();
}

pub fn all(dir: &Path) {
    shot(dir, "74i-note-versions-link", of(thrice()), |h| {
        h.get_by_label_contains("Scratchpad (").click();
    });
    shot(dir, "74j-note-versions", of(thrice()), open);
    let light = of(thrice());
    light.update(|s| s.me.theme = ThemeChoice::Light);
    shot(dir, "74j-note-versions-light", light, open);
    for (tag, size) in [("733x480", [733.0, 480.0]), ("450x300", [450.0, 300.0])] {
        let name = format!("74j-note-versions-{tag}");
        shot_at(dir, &name, of(thrice()), size, open);
    }
    let list = |h: &mut H| {
        open(h);
        h.run_ok();
        h.get_by_label_contains("Choose the newer version")
            .click_accesskit();
    };
    shot(dir, "74k-note-versions-list", of(thrice()), list);
    for (name, size) in [
        ("74m-note-versions-new", SIZE),
        ("74m-note-versions-new-450x300", [450.0, 300.0]),
    ] {
        let fake = of(thrice());
        let f = fake.clone();
        shot_at(dir, name, fake, size, |h| {
            open(h);
            h.run_ok();
            f.update(|s| {
                let e = &mut Arc::make_mut(&mut s.scratchpad)[0];
                let note = texts("Watering plan", FIRST);
                e.write(Author::Program, note, vec![], now_ms());
            });
        });
    }
    shot(dir, "74l-note-versions-files", of(renamed()), open);
    shot_at(
        dir,
        "74l-note-versions-files-450x300",
        of(renamed()),
        [450.0, 300.0],
        open,
    );
}

/// Versions with one text, one of which lost its files.
fn renamed() -> Entry {
    let file = |name: &str| Attached {
        name: name.into(),
        path: Path::new("/Users/jdoe/Pictures").join(name),
        folder: false,
        bytes: Some(48_000),
        files: Some(1),
        kept: None,
    };
    let mut e = note(20, None, "Beds", FIRST);
    e.now.by = Author::Program;
    e.now.at_ms = now_ms() - 3_600_000;
    e.now.files_gone = true;
    let two = vec![file("south-bed.jpg"), file("greenhouse.jpg")];
    let now = now_ms() - 120_000;
    e.write(Author::Program, texts("Watering plan", FIRST), two, now);
    e
}
