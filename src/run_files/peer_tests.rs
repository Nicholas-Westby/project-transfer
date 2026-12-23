//! What a peer announces, or a program gives, is its own to choose, sizes
//! and names included: none of it may panic, or make this computer say
//! more than a few lines.

use super::*;
use crate::protocol::SentFile;
use std::path::PathBuf;

const LINE: &str = "make-pr --body \"$INPUT_BODY\" --shots \"$INPUT_SHOTS\"";

fn inputs() -> Vec<FileInput> {
    let typed = |var: &str, id: &str| crate::input_types::TypedInput {
        var: var.into(),
        kind: crate::input_types::InputType::builtin(id),
    };
    file_inputs(
        LINE,
        &[typed("INPUT_BODY", "file"), typed("INPUT_SHOTS", "files")],
    )
}

fn sent(var: &str, name: &str, size: u64) -> SentFile {
    SentFile {
        var: var.into(),
        name: name.into(),
        size,
    }
}

#[test]
fn sizes_that_overflow_when_added_are_refused_as_too_much() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    let huge = u64::MAX / 2 + 1;
    let files = vec![
        sent("INPUT_BODY", "pr.md", 1),
        sent("INPUT_SHOTS", "a.png", huge),
        sent("INPUT_SHOTS", "b.png", huge),
    ];
    let problems = store
        .room(&inputs(), &files, "Desk", Origin::Afar)
        .unwrap_err();
    assert!(said(&problems).contains("more than the 1.0 GB a run takes"));
}

#[test]
fn too_many_files_is_said_alone_and_briefly() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    let mut files = vec![sent("INPUT_BODY", "pr.md", 1)];
    files.extend((0..100_000).map(|i| sent("INPUT_SHOTS", &format!("-{i}"), 1)));
    let problems = store
        .room(&inputs(), &files, "Desk", Origin::Afar)
        .unwrap_err();
    assert_eq!(
        said(&problems),
        "That is 100001 files, and a run takes at most 100."
    );
}

#[test]
fn what_a_peer_named_is_cut_short_and_the_list_of_problems_too() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    let long = "x".repeat(1_000_000);
    let mut files = vec![
        sent("INPUT_BODY", "pr.md", 1),
        sent(&long, "a.png", 1),
        sent(&long, "b.png", 1),
    ];
    files.extend((0..90).map(|i| sent("INPUT_SHOTS", &format!("-{i}{long}"), 1)));
    let problems = store
        .room(&inputs(), &files, "Desk", Origin::Afar)
        .unwrap_err();
    let text = said(&problems);
    assert!(text.len() < 4_000, "{} bytes", text.len());
    // One for the input it doesn't take, however many files came for it.
    let stray = problems
        .iter()
        .filter(|p| p.text.contains("doesn't take files"));
    assert_eq!(stray.count(), 1);
    assert!(text.ends_with(" more."), "{}", &text[text.len() - 80..]);
}

#[test]
fn too_many_paths_are_refused_before_any_is_looked_at() {
    let paths: Vec<PathBuf> = (0..101)
        .map(|i| PathBuf::from(format!("/nowhere/at/all/{i}.png")))
        .collect();
    let chosen = vec![("INPUT_SHOTS".to_string(), paths)];
    let problems = gather(&inputs(), &chosen, Os::Linux, Origin::Afar).unwrap_err();
    assert_eq!(
        said(&problems),
        "That is 101 files, and a run takes at most 100."
    );
}

#[test]
fn a_path_given_more_than_once_is_said_to_be() {
    let dir = tempfile::tempdir().unwrap();
    let shot = dir.path().join("login.png");
    std::fs::write(&shot, b"png").unwrap();
    let body = dir.path().join("pr.md");
    std::fs::write(&body, b"# Fix").unwrap();
    let chosen = vec![
        ("INPUT_BODY".to_string(), vec![body]),
        (
            "INPUT_SHOTS".to_string(),
            vec![shot.clone(), shot.clone(), shot.clone()],
        ),
    ];
    let problems = gather(&inputs(), &chosen, Os::Linux, Origin::Afar).unwrap_err();
    assert_eq!(
        said(&problems),
        format!(
            "INPUT_SHOTS: `{}` is given more than once. Give each file once.",
            shot.display()
        )
    );
}

#[test]
fn too_many_files_with_long_names_is_said_alone_on_any_system() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    let long = "x".repeat(220);
    let files: Vec<SentFile> = (0..1000)
        .map(|i| sent("INPUT_SHOTS", &format!("{i}{long}.png"), 1))
        .collect();
    let problems = store
        .room(&inputs(), &files, "Desk", Origin::Afar)
        .unwrap_err();
    assert_eq!(
        said(&problems),
        "That is 1000 files, and a run takes at most 100."
    );
}
