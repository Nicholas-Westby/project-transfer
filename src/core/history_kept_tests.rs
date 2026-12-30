//! What the history keeps of the files of its runs, and which it lets go.

use super::*;
use crate::run_files::{Excerpt, Look};

/// A preview of a text that takes `bytes` of memory.
fn preview(bytes: usize) -> Preview {
    let mut preview = Preview {
        size: bytes as u64,
        look: Look::Text(Excerpt {
            text: String::new(),
            lines: None,
            cut: false,
        }),
    };
    let text = "x".repeat(bytes - preview.bytes());
    if let Look::Text(e) = &mut preview.look {
        e.text = text;
    }
    preview
}

fn has_preview(run: &PastRun) -> bool {
    matches!(run.files[0].kept(), Kept::Preview(_))
}

/// Their names stay.
#[test]
fn the_previews_of_the_oldest_runs_make_room_for_newer_ones() {
    let mut h = History::default();
    let row = Row::Here(Uuid::new_v4());
    let mut start = |bytes: usize| {
        let kept = Kept::Preview(preview(bytes).into());
        let file = PastFile::with("INPUT_NOTES", "notes.md", 7, kept);
        h.start(PastRun::new(Uuid::nil(), row, "You".into()).with_files(vec![file]));
        let has: Vec<bool> = h.recent(Uuid::nil(), row).map(has_preview).collect();
        has
    };
    let third = PREVIEWED / 3;
    start(100);
    for _ in 0..2 {
        start(third);
    }
    assert_eq!(start(third - 100), [true; 4]);
    // Newest first. The small one is older than one that has to go.
    assert_eq!(start(200), [true, true, true, false, false]);
    let oldest = &h.recent(Uuid::nil(), row).last().unwrap().files[0];
    assert!(matches!(oldest.kept(), Kept::Dropped));
    assert_eq!((&*oldest.name, oldest.size), ("notes.md", Some(7)));
}

/// A chain and its steps show the same file, which takes its memory once.
/// One whose preview comes later finds its place as any other.
#[test]
fn a_file_that_runs_share_has_one_preview() {
    let mut h = History::default();
    let row = Row::Here(Uuid::new_v4());
    let file = PastFile::with("INPUT_NOTES", "notes.md", 9, Kept::Soon);
    for source in ["the chain", "its step", "its step again"] {
        let run = PastRun::new(Uuid::nil(), row, source.into());
        h.start(run.with_files(vec![file.clone()]));
    }
    // As large as all previews together, so that no second one would fit.
    h.keep_file(&file.slot, Some(preview(PREVIEWED)));
    assert!(h.recent(Uuid::nil(), row).all(has_preview));
    h.keep_file(&file.slot, None);
    let nothing = |r: &PastRun| matches!(r.files[0].kept(), Kept::Nothing);
    assert!(h.recent(Uuid::nil(), row).all(nothing));
}

/// A paired computer names the files it sends, and may name many.
#[test]
fn the_names_of_files_count_towards_the_room_of_a_run() {
    let names = (0..2_000).map(|n| {
        let name = format!("{n:0>60}.png");
        PastFile::with("INPUT_SHOTS", &name, 1, Kept::Nothing)
    });
    let run = PastRun::new(Uuid::nil(), Row::Here(Uuid::nil()), "You".into());
    let run = run.with_files(names.collect());
    assert!(run.truncated);
    assert!(
        (100..2_000).contains(&run.files.len()),
        "{}",
        run.files.len()
    );
}
