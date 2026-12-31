//! The proofs of what is said of the scratchpad.

use super::cores::{Other, two};
use super::desk::Desk;
use crate::core_support::{start, wait};
use egui::{Event, Key};
use project_transfer::core::Action;
use project_transfer::scratchpad::{Change, Note};
use std::path::Path;

const NAME: &str = "Note name";
const TEXT: &str = "Note text";
/// Words that are in no file by chance.
const SEEDS: &str = "borage, lovage and\ntwo rows of chervil";

fn note(d: &mut Desk, name: &str, text: &str) {
    d.enter(NAME, name);
    d.enter(TEXT, text);
    d.press("Save note");
    // All of it is off until the note is saved.
    d.until("the note", |d| d.on(|n| n == "Clear note").is_some());
}

fn scratchpad() -> Desk {
    let mut d = Desk::alone();
    d.press("Scratchpad");
    d
}

pub fn note_takes_text() {
    let mut d = scratchpad();
    d.enter(TEXT, "typed, ");
    d.h.event(Event::Paste("then pasted".into()));
    d.rest();
    assert_eq!(d.value(TEXT).as_deref(), Some("typed, then pasted"));
}

/// The files under `at` that hold `word`, whatever else they hold.
fn holding(at: &Path, word: &str) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(at).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(holding(&path, word));
        } else if let Ok(bytes) = std::fs::read(&path)
            && bytes.windows(word.len()).any(|w| w == word.as_bytes())
        {
            found.push(path);
        }
    }
    found
}

pub fn notes_stay_in_memory() {
    let mut d = scratchpad();
    note(&mut d, "Seeds", SEEDS);
    // What is saved to a file is found that way.
    d.press("Close");
    d.project("Lovage bed", &[]);
    d.core.settle();
    assert!(!holding(d.path(), "Lovage bed").is_empty());
    assert_eq!(d.state().scratchpad.iter().count(), 1);
    for word in ["borage", "chervil", "Seeds"] {
        assert_eq!(holding(d.path(), word), Vec::<std::path::PathBuf>::new());
    }
}

pub fn notes_go_with_the_app() {
    let mut d = scratchpad();
    note(&mut d, "Seeds", SEEDS);
    assert_eq!(d.state().scratchpad.iter().count(), 1);
    let dir = d.quit();
    let mut d = Desk::over(start(dir.path()), dir);
    d.press_like("Scratchpad");
    assert_eq!(d.state().scratchpad.iter().count(), 0);
    assert!(d.control(|n| n.starts_with("Open note")).is_none());
    assert_eq!(d.value(TEXT).as_deref(), Some(""));
}

pub fn saved_note_reopens() {
    let mut d = scratchpad();
    note(&mut d, "Seeds", SEEDS);
    d.press("New note");
    note(&mut d, "Tools", "a rake");
    assert_eq!(d.value(TEXT).as_deref(), Some("a rake"));
    d.press("Open note (2)");
    d.press("Seeds");
    assert_eq!(d.value(NAME).as_deref(), Some("Seeds"));
    assert_eq!(d.value(TEXT).as_deref(), Some(SEEDS));
}

pub fn copy_text_takes_all() {
    let mut d = scratchpad();
    let long: String = (1..=200).map(|n| format!("bed {n}\n")).collect();
    let long = long.trim_end();
    note(&mut d, "Beds", long);
    assert_eq!(d.copied, None);
    d.press("Copy text");
    assert_eq!(d.copied.as_deref(), Some(long));
}

/// A saved note of which Shed was sent a copy.
fn sent() -> (Desk, Other) {
    let (mut d, there) = two();
    d.press("Scratchpad");
    note(&mut d, "Seeds", SEEDS);
    d.press("To Shed");
    d.press("Shed");
    d.press("Send copy");
    d.until("the copy", |d| d.says("Copy delivered."));
    (d, there)
}

pub fn note_copy_arrives() {
    let (_d, there) = sent();
    let mut there = there.window();
    there.press_like("Scratchpad");
    there.press_like("Open note");
    there.press("From Desk · Seeds");
    assert_eq!(there.value(NAME).as_deref(), Some("Seeds"));
    assert_eq!(there.value(TEXT).as_deref(), Some(SEEDS));
}

pub fn sent_note_stays() {
    let (mut d, there) = sent();
    // The copy is another one: what happens to it there changes nothing here.
    let copy = there.core.state().scratchpad.iter().next().unwrap().clone();
    let other = Note {
        name: "Seeds".into(),
        text: "none".into(),
    };
    let edit = Change::Save(Some(copy.id), other, Vec::new());
    there
        .core
        .act(Action::Scratchpad(uuid::Uuid::new_v4(), edit));
    wait(&there.core, "the edit there", |s| {
        s.scratchpad.iter().any(|e| e.now.note.text == "none")
    });
    d.rest();
    assert_eq!(d.value(TEXT).as_deref(), Some(SEEDS));
    d.key(Key::Escape);
    d.press_like("Scratchpad");
    d.press("Open note (1)");
    d.press("Seeds");
    assert_eq!(d.value(TEXT).as_deref(), Some(SEEDS));
}
