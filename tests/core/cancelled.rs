//! A push that its user cancels while a large folder goes on the other
//! computer. That one goes on with it, as it hears nothing of that, and
//! meanwhile its user here changes their mind.

use crate::continuous_lets_go::{FILES, count, on_both};
use crate::core_support::batch::read;
use crate::core_support::continuous::*;
use crate::core_support::wait;
use project_transfer::core::{Action, TransferState};
use project_transfer::model::Direction;
use std::cell::Cell;
use std::path::Path;
use std::time::Duration;

/// How many files the recovery history of the computer in `dir` has.
fn kept(dir: &Path) -> usize {
    let dir = dir.join("home/recovery");
    std::fs::read_dir(dir).map_or(0, |all| all.count())
}

/// The next push looks at the other copy once that is done with it. Half way,
/// the folder would read as one that both have.
#[test]
fn a_folder_that_is_put_back_after_it_stays_on_both() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    for n in 0..FILES {
        on_both(&t, &format!("lib/{n}.md"));
    }
    save(&t.here.join("plan.md"), "two");
    t.transfer(Direction::Push);
    let (lib, bin) = (t.here.join("lib"), t.here.with_file_name("lib"));
    until("the folder to be moved", || {
        std::fs::rename(&lib, &bin).is_ok()
    });
    let before = kept(db.path());
    t.a.act(Action::Prepare(t.ask(Direction::Push)));
    wait(&t.a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    t.a.act(Action::Execute);
    until("the other computer to begin with it", || {
        kept(db.path()) > before + 5
    });
    t.a.act(Action::CancelTransfer);
    wait(&t.a, "it to stop", |s| !s.transfer.busy());
    t.a.act(Action::DismissTransfer);
    until("the folder to be put back", || {
        std::fs::rename(&bin, &lib).is_ok()
    });
    save(&t.here.join("plan.md"), "three");
    t.transfer(Direction::Push);
    assert_eq!(read(&t.there.join("plan.md")), "three");
    // Whatever is left of the first one goes on until then.
    let last = Cell::new(0);
    until("the other computer to be done", || {
        std::thread::sleep(Duration::from_millis(500));
        let now = kept(db.path());
        last.replace(now) == now
    });
    // A pull would take what isn't there for what its user there removed.
    t.transfer(Direction::Pull);
    let both = [&t.there.join("lib"), &lib].map(|lib| count(lib));
    assert_eq!(both, [FILES; 2]);
}
