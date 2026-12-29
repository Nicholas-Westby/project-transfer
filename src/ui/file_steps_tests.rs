use super::*;
use crate::viewer::{Copies, Opener, Shown};
use egui::RawInput;
use std::sync::Arc;

fn ask(n: u32) -> FileAsk {
    FileAsk {
        peer: uuid::Uuid::from_u128(2),
        project: uuid::Uuid::from_u128(10),
        folder: uuid::Uuid::from_u128(20),
        local_root: "/work/app".into(),
        rel: format!("bed-{n}.md"),
        copies: Copies::Both,
        opener: Opener::Page(None),
    }
}

/// What is beside file `now` among the files `all`.
fn steps(all: &[u32], now: u32) -> Steps {
    Steps::among(all, |n| n.cmp(&now), |n| Some(ask(*n)))
}

#[test]
fn the_files_beside_one_are_those_of_its_list() {
    let steps = |now| {
        let s = steps(&[2, 4, 6], now);
        let rel = |a: Option<FileAsk>| a.map(|a| a.rel);
        (s.at, rel(s.before), rel(s.after))
    };
    let file = |n: u32| Some(ask(n).rel);
    assert_eq!(steps(2), (Some((1, 3)), None, file(4)));
    assert_eq!(steps(4), (Some((2, 3)), file(2), file(6)));
    assert_eq!(steps(6), (Some((3, 3)), file(4), None));
    // It went off the list: beside where it was.
    assert_eq!(steps(5), (None, file(4), file(6)));
    assert_eq!(steps(1), (None, None, file(2)));
    assert_eq!(steps(7), (None, file(6), None));
}

#[test]
fn one_file_alone_has_nothing_beside_it() {
    assert!(!steps(&[2], 2).any());
    assert!(!steps(&[], 2).any());
    assert!(steps(&[4], 2).any());
}

/// The viewer over file `n`, whose copies were read or not.
fn view(n: u32, read: bool) -> FileView {
    FileView {
        ask: ask(n),
        opened: n.into(),
        shown: read.then(|| Arc::new(Shown::build(None, None))),
    }
}

#[test]
fn the_file_before_stays_in_sight_for_the_moment_the_next_is_read() {
    let ctx = Context::default();
    let mut viewed = Viewed::default();
    let mut at = |time: f64, now: Option<FileView>| {
        let input = RawInput {
            time: Some(time),
            ..Default::default()
        };
        let mut still = None;
        let mut out = ctx.run_ui(input, |ui| still = viewed.follow(ui.ctx(), now.as_ref()));
        // Nothing is painted, so the font textures are never needed.
        out.textures_delta.clear();
        still.map(|v| v.opened)
    };
    // The first one has none before it.
    assert_eq!(at(1.0, Some(view(1, false))), None);
    assert_eq!(at(1.1, Some(view(1, true))), None);
    assert_eq!(at(5.0, Some(view(2, false))), Some(1));
    assert_eq!(at(5.1, Some(view(2, false))), Some(1));
    assert_eq!(at(5.3, Some(view(2, false))), None, "it takes long");
    assert_eq!(at(5.4, Some(view(2, true))), None);
    assert_eq!(at(6.0, Some(view(3, false))), Some(2));
    // Closed, and opened again.
    assert_eq!(at(6.1, None), None);
    assert_eq!(at(6.2, Some(view(4, false))), None);
}
