//! Files that a program writes and keeps open, as it does a log. Windows
//! tells nobody of that, and its folder's list, by which most passes go,
//! still has such a file as it was before.

use crate::core_support::batch::read;
use crate::core_support::continuous::*;
use project_transfer::model::Direction;
use std::fs::File;
use std::io::Write;
use std::path::Path;

fn opened(path: &Path) -> File {
    File::options().append(true).open(path).unwrap()
}

#[test]
fn what_is_written_to_an_open_file_goes_too() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("log.txt", "1"), ("plan.md", "a")]);
    t.on(Direction::Push);
    let mut log = opened(&t.here.join("log.txt"));
    log.write_all(b"2").unwrap();
    arrives(&t.there.join("log.txt"), "12");
    // Also beside a file that is told of.
    log.write_all(b"3").unwrap();
    save(&t.here.join("plan.md"), "b");
    arrives(&t.there.join("plan.md"), "b");
    arrives(&t.there.join("log.txt"), "123");
}

#[test]
fn and_what_is_written_there_comes() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("log.txt", "1"), ("plan.md", "a")]);
    t.on(Direction::Pull);
    let mut log = opened(&t.there.join("log.txt"));
    log.write_all(b"2").unwrap();
    arrives(&t.here.join("log.txt"), "12");
    log.write_all(b"3").unwrap();
    save(&t.there.join("plan.md"), "b");
    arrives(&t.here.join("plan.md"), "b");
    arrives(&t.here.join("log.txt"), "123");
}

/// The pass that would replace it doesn't know. The other computer looks at
/// the file itself before it writes over it.
#[test]
fn what_a_program_there_wrote_to_an_open_file_stays() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("log.txt", "1"), ("plan.md", "a")]);
    let id = t.on(Direction::Push);
    save(&t.here.join("plan.md"), "b");
    arrives(&t.there.join("plan.md"), "b");
    let mut log = opened(&t.there.join("log.txt"));
    log.write_all(b" theirs").unwrap();
    save(&t.here.join("log.txt"), "1 and mine");
    t.says(id, "log.txt changed on both computers");
    assert_eq!(read(&t.there.join("log.txt")), "1 theirs");
    assert_eq!(read(&t.here.join("log.txt")), "1 and mine");
}
