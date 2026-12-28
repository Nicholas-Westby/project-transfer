//! The files of a scratchpad note: adding and removing them, sending them
//! with a way to stop, and saving the ones that came.

use crate::ui_support::{FakeBackend, SIZE, build};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, NoteSending};
use project_transfer::scratchpad::files::{Attached, Shelf};
use project_transfer::scratchpad::{Change, Done, Entry, Note};
use project_transfer::ui::{App, FolderPicker};
use std::path::PathBuf;
use std::sync::Arc;

type H = Harness<'static, App>;

struct Picks {
    folder: PathBuf,
    files: Vec<PathBuf>,
}

impl FolderPicker for Picks {
    fn pick_folder(&self, _: &str) -> Option<PathBuf> {
        Some(self.folder.clone())
    }

    fn pick_files(&self, _: &str, _: bool) -> Vec<PathBuf> {
        self.files.clone()
    }
}

fn click(h: &mut H, label: &str) {
    h.get_by_label(label).click();
    h.run_ok();
}

/// The scratchpad open, with a picker that gives `beds` and `plan.txt`.
fn open(f: &Arc<FakeBackend>, dir: &std::path::Path) -> H {
    let (folder, plan) = (dir.join("beds"), dir.join("plan.txt"));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(&plan, "mint").unwrap();
    let picks = Picks {
        folder,
        files: vec![plan],
    };
    let mut h = build(f.clone(), Box::new(picks), SIZE, 1., false);
    h.run_ok();
    let name = match f.snapshot_len() {
        0 => "Scratchpad".to_owned(),
        n => format!("Scratchpad ({n})"),
    };
    click(&mut h, &name);
    h
}

trait Len {
    fn snapshot_len(&self) -> usize;
}

impl Len for Arc<FakeBackend> {
    fn snapshot_len(&self) -> usize {
        use project_transfer::ui::Backend;
        self.snapshot().scratchpad.len()
    }
}

#[test]
fn files_alone_make_a_note_that_can_be_sent_and_stopped() {
    let d = tempfile::tempdir().unwrap();
    let f = FakeBackend::seeded();
    let mut h = open(&f, d.path());
    click(&mut h, "Attach files");
    click(&mut h, "Add files…");
    click(&mut h, "Files (1)");
    click(&mut h, "Add a folder…");
    click(&mut h, "Files (2)");
    h.get_by_label("beds · folder");
    click(&mut h, "Remove beds");
    click(&mut h, "Files (1)");
    h.get_by_label_contains("plan.txt · 4");
    h.key_press(egui::Key::Escape);
    h.run_ok();
    if h.query_by_label("Choose a computer").is_some() {
        click(&mut h, "Choose a computer");
        click(&mut h, "Desktop Swift Heron");
    }
    click(&mut h, "Send copy");
    let actions = f.actions();
    let Some(Action::Scratchpad(job, Change::Send(_, _, files))) = actions.last().cloned() else {
        panic!("{actions:?}")
    };
    assert_eq!(files.len(), 1);
    // It can be stopped before the first byte goes.
    f.update(|s| {
        s.note_sending = Some(NoteSending {
            request: job,
            done: 0,
            total: 0,
        });
    });
    h.run_ok();
    h.get_by_label("Preparing the files…");
    h.get_by_label("Stop sending");
    f.update(|s| {
        s.note_sending = Some(NoteSending {
            request: job,
            done: 1_000_000,
            total: 4_000_000,
        });
    });
    h.run_ok();
    click(&mut h, "Stop sending");
    assert_eq!(f.actions().last(), Some(&Action::StopNote(job)));
    f.update(|s| {
        s.note_sending = None;
        s.scratch_result = Some((job, Ok(Done::Stopped)));
    });
    h.run_ok();
    h.get_by_label("Stopped. The note was not sent.");
}

#[test]
fn received_files_are_saved_to_a_folder_or_shown() {
    use project_transfer::manifest::{Entry as Item, Kind};
    let (d, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let kind = Kind::File {
        size: 4,
        mtime_ms: 0,
        exec: false,
    };
    let items = [Item {
        rel: "mint.txt".into(),
        kind,
    }];
    let kept = Shelf::open(home.path()).room(&items).unwrap();
    std::fs::write(kept.path.join("mint.txt"), "mint").unwrap();
    let files: Vec<Attached> = kept.attached(&items);
    let f = FakeBackend::seeded();
    let id = uuid::Uuid::from_u128(70);
    f.update(|s| {
        let peer = s.peers[0].peer.clone();
        let entry = Entry {
            id,
            from: Some(peer.id),
            sender: Some(peer.name),
            at_ms: 0,
            files: files.clone(),
            note: Note {
                name: "Beds".into(),
                text: String::new(),
            },
        };
        s.scratchpad = vec![entry].into();
    });
    let mut h = open(&f, d.path());
    // It came without a text, which is nothing to complain of.
    let save = h.get_by_label("Send copy");
    assert!(save.accesskit_node().is_disabled() || f.actions().is_empty());
    click(&mut h, "Files (1)");
    click(&mut h, "Save all to a folder…");
    let actions = f.actions();
    let Some(Action::Scratchpad(job, Change::CopyFiles(all, to))) = actions.last().cloned() else {
        panic!("{actions:?}")
    };
    assert_eq!((all, to.clone()), (files, d.path().join("beds")));
    f.update(|s| s.scratch_result = Some((job, Ok(Done::Copied(1, to)))));
    h.run_ok();
    h.get_by_label_contains("Saved 1 file to");
}
