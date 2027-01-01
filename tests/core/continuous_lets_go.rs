//! What takes long ends with Stop too, on whichever computer that is chosen:
//! a large folder that goes file by file, and a file whose computer hangs in
//! the middle of it.

use crate::core_support::batch::read;
use crate::core_support::continuous::*;
use crate::core_support::wait;
use project_transfer::core::{Action, OnNow, TransferState};
use project_transfer::model::{CommandId, Direction};
use project_transfer::transfer::TransferRequest;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How many files the folder has. One more is beside it, or a pass would
/// take none of them away.
pub const FILES: usize = 1_500;

pub fn count(folder: &Path) -> usize {
    std::fs::read_dir(folder).map_or(0, |all| all.count())
}

/// Puts `rel` on both computers, alike to the time.
pub fn on_both(t: &Two, rel: &str) {
    let at = std::time::SystemTime::now();
    for copy in [&t.here, &t.there] {
        let file = copy.join(rel);
        save(&file, "x");
        let file = std::fs::File::options().write(true).open(file).unwrap();
        file.set_modified(at).unwrap();
    }
}

pub struct Going {
    pub t: Two,
    /// The one that takes it away.
    pub id: CommandId,
    /// On the computer that it goes from.
    pub lib: PathBuf,
    _dirs: [tempfile::TempDir; 2],
}

/// The folder was taken away on the computer that the files come from, and
/// is just on its way out of the other copy. The first of `all` brings that
/// about, and the others are on beside it.
pub fn going(all: &[Direction]) -> Going {
    let direction = all[0];
    let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let t = two(dirs[0].path(), dirs[1].path(), &[("plan.md", "one")]);
    // Both have them without a push, which writes each file out to the disk.
    // For so many of them that takes a Mac minutes.
    for n in 0..=FILES {
        on_both(&t, &format!("rest/{n}.md"));
        if n < FILES {
            on_both(&t, &format!("lib/{n}.md"));
        }
    }
    let ids: Vec<_> = all.iter().map(|way| t.on(*way)).collect();
    let id = ids[0];
    let (from, to) = match direction {
        Direction::Push => (&t.here, &t.there),
        Direction::Pull => (&t.there, &t.here),
    };
    let away = from.with_file_name("lib");
    until("the folder to be moved", || {
        std::fs::rename(from.join("lib"), &away).is_ok()
    });
    let lib = to.join("lib");
    until("the first of its files to go", || count(&lib) < FILES);
    Going {
        t,
        id,
        lib,
        _dirs: dirs,
    }
}

/// How many are left, of which none goes any more, but for the one that was
/// going just then.
fn stays(lib: &Path) -> usize {
    let as_stopped = count(lib);
    std::thread::sleep(Duration::from_millis(700));
    let left = count(lib);
    assert!(as_stopped - left <= 1, "it went on: {as_stopped}, {left}");
    left
}

#[test]
fn a_folder_that_goes_stops_with_it_and_goes_the_next_time() {
    for (direction, cut) in [
        (Direction::Push, "The last push was cut short"),
        (Direction::Pull, "The last pull was cut short after "),
    ] {
        let g = going(&[direction]);
        let at = Instant::now();
        g.t.a.act(Action::StopCommand(g.id));
        g.t.over(g.id);
        wait(&g.t.b, "it to be over there", |s| s.continuous.is_empty());
        // Far more than it takes, as a busy computer needs a while for the
        // connection by which the other one hears of it.
        let took = at.elapsed();
        assert!(
            took < Duration::from_secs(20),
            "{direction:?} took {took:?}"
        );
        // A quick disk is through in the moment that a pass has for its end.
        if stays(&g.lib) > 0 {
            let printed = g.t.printed(g.id);
            assert!(printed.iter().any(|l| l.starts_with(cut)), "{printed:#?}");
        }
        g.t.run(g.id);
        until("the rest to go", || !g.lib.exists());
        assert_eq!(count(&g.lib.with_file_name("rest")), FILES + 1);
    }
}

#[test]
fn the_other_user_stops_a_folder_that_goes_there_and_hears_how_many_went() {
    let g = going(&[Direction::Push]);
    let theirs = g.t.b.state().continuous[0].id;
    g.t.b.act(Action::StopTheirs(theirs));
    wait(&g.t.b, "it to be over there", |s| s.continuous.is_empty());
    let went = FILES - stays(&g.lib);
    let said = activity(&g.t.b).into_iter();
    let ended = |l: &String| l.starts_with("Stopped the continuous push of `garden`");
    let said = said.rev().find(ended).expect("said there");
    // The one that was going as it was chosen went after that, which can be
    // the first.
    let told: usize = match said.rsplit_once(" It brought ") {
        Some((_, told)) => {
            let (told, _) = told.split_once(" file").expect("how many");
            told.replace(',', "").parse().unwrap()
        }
        None if said.ends_with(" Nothing came.") => 0,
        None => panic!("how many? {said}"),
    };
    assert!([went, went - 1].contains(&told), "{said}, {went} went");
}

/// Nothing more comes of it, and its connection stays open. Its user there
/// goes on without it at once.
#[test]
fn the_other_user_stops_one_whose_computer_hangs_and_pulls() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two_open(da.path(), db.path(), &[("plan.md", "one")]);
    let id = t.on(Direction::Push);
    t.door.slow(20);
    let film = "0123456789abcdef".repeat(1 << 20);
    save(&t.here.join("film.bin"), &film);
    wait(&t.a, "the file to be on its way", |s| {
        let on = s.ongoing(id);
        on.is_some_and(|o| matches!(o.now, OnNow::Moving { files: 1, .. }))
    });
    t.door.slow(600_000);
    let theirs = t.b.state().continuous[0].id;
    t.b.act(Action::StopTheirs(theirs));
    wait(&t.b, "it to be over there", |s| s.continuous.is_empty());

    let ask = TransferRequest {
        peer: t.a_id,
        ..t.ask(Direction::Pull)
    };
    let at = Instant::now();
    loop {
        t.b.act(Action::Prepare(ask.clone()));
        wait(&t.b, "an answer", |s| {
            matches!(
                s.transfer,
                TransferState::Ready(_) | TransferState::Failed(_)
            )
        });
        t.b.act(Action::Execute);
        wait(&t.b, "its end", |s| {
            matches!(
                s.transfer,
                TransferState::Finished(_) | TransferState::Failed(_)
            )
        });
        let said = format!("{:?}", t.b.state().transfer);
        t.b.act(Action::DismissTransfer);
        t.b.settle();
        if t.there.join("film.bin").exists() {
            break;
        }
        assert!(at.elapsed() < Duration::from_secs(20), "{said}");
        std::thread::sleep(Duration::from_millis(500));
    }
    assert!(read(&t.there.join("film.bin")) == film);
    let left = std::fs::read_dir(&t.there).unwrap();
    let left: Vec<_> = left.map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left.len(), 2, "nothing of the one that hung: {left:?}");
}
