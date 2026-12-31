//! How long a save takes to the other computer in projects of many files,
//! and what a continuous push or pull costs while nothing changes. By hand,
//! and in release, as a build that isn't optimised is several times slower:
//! `cargo test --release --test core continuous_speed -- --ignored --nocapture`

use crate::core_support::continuous::*;
use project_transfer::core::Action;
use project_transfer::model::Direction;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

/// `n` files of a few hundred bytes, 40 to a folder, as old as `at` says.
fn fill(root: &Path, n: usize, at: SystemTime) {
    for i in 0..n {
        let dir = root.join(format!("part{}/section{}", i / 2_000, i / 40 % 50));
        if i % 40 == 0 {
            std::fs::create_dir_all(&dir).unwrap();
        }
        let path = dir.join(format!("page {i}.md"));
        let text = format!("Page {i}.\n").repeat(20 + i % 7);
        std::fs::write(&path, text).unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(at).unwrap();
    }
}

#[test]
#[ignore = "times passes over many files, which takes minutes"]
fn a_save_and_a_quiet_minute_in_projects_of_many_files() {
    let sizes = std::env::var("FILES").unwrap_or("1000 10000 50000".into());
    for n in sizes.split_whitespace().map(|n| n.parse().unwrap()) {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        // The app's own pace.
        let t = two_with(
            da.path(),
            db.path(),
            &[("plan.md", "one")],
            Default::default(),
        );
        // Written to both rather than sent, and held by both once any
        // transfer went.
        let at = SystemTime::now() - Duration::from_secs(3_600);
        fill(&t.here, n, at);
        fill(&t.there, n, at);
        save(&t.here.join("plan.md"), "two");
        t.transfer(Direction::Push);

        let way = match std::env::var_os("PULL") {
            Some(_) => Direction::Pull,
            None => Direction::Push,
        };
        let (from, to) = match way {
            Direction::Push => (&t.here, &t.there),
            Direction::Pull => (&t.there, &t.here),
        };
        let began = Instant::now();
        let id = t.on(way);
        println!("{n} files: {way:?} is on after {:.2?}", began.elapsed());
        let mut took = Vec::new();
        for i in 0..11 {
            std::thread::sleep(Duration::from_millis(700));
            let text = format!("draft {i}");
            save(&from.join("plan.md"), &text);
            let saved = Instant::now();
            arrives(&to.join("plan.md"), &text);
            took.push(saved.elapsed());
            t.waits(id);
        }
        took.sort();
        println!(
            "{n} files: a save is there after {:.2?} (from {:.2?} to {:.2?})",
            took[5], took[0], took[10]
        );
        // To compare with: what the two cost with none on.
        if std::env::var_os("OFF").is_some() {
            t.a.act(Action::StopCommand(id));
            t.over(id);
        }
        let quiet: u64 = std::env::var("QUIET").map_or(0, |s| s.parse().unwrap());
        println!(
            "{n} files: quiet for {quiet} s, process {}",
            std::process::id()
        );
        std::thread::sleep(Duration::from_secs(quiet));
        println!("{n} files: over");
    }
}
