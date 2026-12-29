//! Home: how the projects of a group stand with the other computer.

use super::super::{SMALLEST, home};
use super::{FakeBackend, shot, shot_at};
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Arrival, Checked};
use project_transfer::model::ThemeChoice;
use project_transfer::scratchpad::files::Attached;
use project_transfer::scratchpad::{Entry, Note};
use project_transfer::transfer::changed::Edit;
use project_transfer::transfer::check::{Found, Newer, Side};
use project_transfer::transfer::listed::{Listed, Listing};
use project_transfer::transfer::projects::now_ms;
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;
use uuid::Uuid;

/// The seeded projects as checks can find them, one of each kind.
fn checked() -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(|s| {
        let newer = |here, there| {
            Ok(Found::Newer(Newer {
                here,
                there,
                description: None,
            }))
        };
        let found = [
            newer(5, 2),
            Ok(Found::Same),
            newer(0, 3),
            Err("It is in use.".to_string()),
        ];
        let ids: Vec<_> = s.projects.iter().map(|p| p.id).collect();
        for (id, found) in ids.into_iter().zip(found) {
            let list = Default::default();
            let at_ms = now_ms() - 180_000;
            s.changes.checked.insert(id, Checked { at_ms, found, list });
        }
    });
    f
}

/// The first project with files changed here, there and on both.
pub fn listed(many: u32) -> Arc<FakeBackend> {
    let f = checked();
    f.update(|s| {
        let p = &s.projects[0];
        let (id, folder) = (p.id, p.folders[0].id);
        let name = p.folders[0].name.clone();
        let of = |rel: &str, edit| Listed {
            folder,
            rel: rel.into(),
            edit,
        };
        let mut here = vec![
            of("src/beds/layout.rs", Edit::Changed),
            of("src/beds/rotation.rs", Edit::Added),
            of("docs/old-sketch.md", Edit::Removed),
        ];
        for n in 0..many {
            here.push(of(&format!("data/samples/sample-{n:03}.csv"), Edit::Added));
        }
        let there = vec![
            of(
                "assets/plans/a-long-folder-name-for-the-allotment/north-bed.svg",
                Edit::Changed,
            ),
            of("README.md", Edit::Changed),
        ];
        let list = Listing {
            folders: vec![(folder, name)],
            both: vec![(of("Cargo.toml", Edit::Changed), Some(Side::Here))],
            recorded: true,
            here,
            there,
            ..Default::default()
        };
        let c = s.changes.checked.get_mut(&id).unwrap();
        c.found = Ok(Found::Newer(Newer {
            here: list.here.len() as u64 + 1,
            there: 2,
            description: None,
        }));
        c.list = Arc::new(list);
    });
    f
}

/// One file and the description changed here, and hundreds of files there.
fn uneven() -> Arc<FakeBackend> {
    let f = listed(0);
    f.update(|s| {
        let c = s.changes.checked.get_mut(&s.projects[0].id).unwrap();
        c.found = Ok(Found::Newer(Newer {
            here: 1,
            there: 640,
            description: Some(Side::Here),
        }));
        let list = Arc::make_mut(&mut c.list);
        list.both.clear();
        list.here.truncate(1);
        let one = list.there[0].clone();
        let more = (0..498).map(|n| Listed {
            rel: format!("data/samples/sample-{n:03}.csv"),
            ..one.clone()
        });
        list.there.extend(more);
        list.cut_there = true;
    });
    f
}

/// A push that came, a note, and what an earlier version sent as messages.
pub fn waiting() -> Arc<FakeBackend> {
    let f = checked();
    f.update(|s| {
        s.me.recovery.enabled = true;
        let p = &s.projects[1];
        s.arrivals = vec![Arrival {
            id: Uuid::from_u128(71),
            at_ms: now_ms() - 600_000,
            project: p.id,
            project_name: p.name.clone(),
            from: s.peers[0].peer.name.clone(),
            files: 14,
            removed: 2,
            kept: 5,
            failed: 1,
            asked: false,
        }];
        s.scratchpad = Arc::new(vec![Entry {
            id: Uuid::from_u128(72),
            from: Some(s.peers[0].peer.id),
            sender: Some(s.peers[0].peer.name.clone()),
            at_ms: now_ms(),
            files: vec![Attached {
                name: "beds.svg".into(),
                path: "/tmp/beds.svg".into(),
                folder: false,
                bytes: Some(4_000),
                files: Some(1),
                kept: None,
            }],
            note: Note {
                name: "Seed list".into(),
                text: "Mint".into(),
            },
        }]);
    });
    f
}

fn find(h: &mut Harness<'static, App>, text: &str) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.run_steps(4);
    h.get_by_label("What to find").type_text(text);
    h.run_steps(4);
}

pub fn all(dir: &Path) {
    shot(dir, "00i-find", checked(), |h| find(h, "gar"));
    shot(dir, "00j-find-nothing", checked(), |h| find(h, "zebra"));
    shot_at(dir, "00k-find-small", checked(), SMALLEST, |h| find(h, "s"));
    let inbox = |h: &mut Harness<'static, App>| {
        h.get_by_label_contains("Inbox").click();
        h.run_steps(4);
    };
    shot(dir, "00l-inbox", waiting(), inbox);
    shot(dir, "00m-inbox-empty", checked(), inbox);
    shot_at(dir, "00n-inbox-small", waiting(), SMALLEST, inbox);
    shot(dir, "00f-cards", listed(0), |_| {});
    shot(dir, "00g-cards-many", listed(45), |_| {});
    shot_at(dir, "00h-cards-small", listed(0), SMALLEST, |_| {});
    shot(dir, "00p-cards-uneven", uneven(), |_| {});
    shot(dir, "00-home", checked(), home);
    let light = checked();
    light.update(|s| s.me.theme = ThemeChoice::Light);
    shot(dir, "00b-home-light", light, home);
    shot_at(dir, "00c-home-small", checked(), SMALLEST, home);
    shot(dir, "00d-home-unchecked", FakeBackend::seeded(), home);
    let none = FakeBackend::seeded();
    none.update(|s| s.projects.clear());
    shot(dir, "00o-home-no-projects", none, home);
    let off = checked();
    off.update(|s| s.peers.iter_mut().for_each(|p| p.online = false));
    shot(dir, "00e-home-offline", off, home);
}
