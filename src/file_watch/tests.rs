use super::look::look;
use super::*;
use crate::ignore_rules::{Conditional, IgnoreSpec};
use crate::manifest::Reads;
use std::fs;
use std::time::Instant as Clock;
use tokio::time::timeout;

const LONG: Duration = Duration::from_secs(120);

/// `ms` after `from`.
fn at(from: Clock, ms: u64) -> Clock {
    from + Duration::from_millis(ms)
}

#[test]
fn a_change_goes_once_files_are_left_alone_and_never_waits_long() {
    let t = Clock::now();
    let usual = Timing::default();
    let mut d = Debounce::new(usual.quiet, usual.most);
    assert_eq!(d.due(), None);
    d.noted(t);
    assert_eq!(d.due(), Some(at(t, 400)));
    // A program that saves in steps, or someone who goes on typing.
    d.noted(at(t, 300));
    assert_eq!(d.due(), Some(at(t, 700)));
    for ms in [600, 900, 1200, 1500, 1800] {
        d.noted(at(t, ms));
    }
    assert_eq!(d.due(), Some(at(t, 2000)), "two seconds after the first");
    d.clear();
    assert_eq!(d.due(), None);
    d.noted(at(t, 5000));
    assert_eq!(d.due(), Some(at(t, 5400)));
}

pub(super) struct Garden {
    pub(super) dir: tempfile::TempDir,
}

impl Garden {
    pub(super) fn new() -> Garden {
        let dir = tempfile::tempdir().unwrap();
        let g = Garden { dir };
        g.put("plan.md", "one");
        g.put("notes/a.md", "a");
        g.put("target/debug/old.o", "o");
        g
    }

    pub(super) fn root(&self) -> PathBuf {
        // As the app has it: without the short names of Windows' temp folder.
        self.dir.path().join("garden")
    }

    pub(super) fn put(&self, rel: &str, text: &str) {
        let path = self.root().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub(super) fn place(&self) -> Place {
        let spec = IgnoreSpec {
            patterns: vec!["target/".into()],
            ..Default::default()
        };
        Place {
            root: self.root(),
            rules: Matcher::new(&spec).unwrap(),
        }
    }
}

/// Never looks by itself, so that only the system can have told.
pub(super) fn told_only() -> Timing {
    Timing {
        quiet: Duration::from_millis(50),
        most: Duration::from_millis(200),
        look: LONG * 100,
        often: LONG * 100,
    }
}

pub(super) async fn next(heard: &mut watch::Receiver<State>, after: u64) -> u64 {
    let all = heard.wait_for(|s| s.changes > after);
    let state = timeout(LONG, all).await.expect("nothing was noticed");
    state.unwrap().changes
}

/// Waits until the system tells of this folder at all, which it starts to
/// some time after it was asked.
pub(super) async fn awake(g: &Garden, heard: &mut watch::Receiver<State>) -> u64 {
    let started = next(heard, 0).await;
    for n in 0.. {
        g.put("awake.md", &n.to_string());
        let told = heard.wait_for(|s| s.changes > started);
        if let Ok(Ok(s)) = timeout(Duration::from_millis(300), told).await {
            return s.changes;
        }
        assert!(n < 400, "the system never told of a change");
    }
    unreachable!()
}

/// What the count is once nothing more is told of what was written so far. The
/// system has no word for that.
pub(super) async fn settled(heard: &mut watch::Receiver<State>, mut seen: u64) -> u64 {
    let more = Duration::from_millis(400);
    while let Ok(Ok(s)) = timeout(more, heard.wait_for(|s| s.changes > seen)).await {
        seen = s.changes;
    }
    seen
}

async fn tells(asks: Asks) {
    let g = Garden::new();
    let watch = FileWatch::by(vec![g.place()], told_only(), asks);
    let mut heard = watch.heard();
    let mut seen = awake(&g, &mut heard).await;
    assert_eq!(watch.state().slow, None);
    // In a folder, in one made since, and one that goes.
    g.put("notes/a.md", "changed");
    seen = next(&mut heard, seen).await;
    g.put("new/deep/b.md", "b");
    seen = next(&mut heard, seen).await;
    seen = settled(&mut heard, seen).await;
    g.put("new/deep/c.md", "c");
    seen = next(&mut heard, seen).await;
    fs::remove_file(g.root().join("plan.md")).unwrap();
    next(&mut heard, seen).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_system_tells_of_what_changes_anywhere_in_the_folder() {
    tells(Asks::Trees).await;
}

/// As on Linux, where a folder that is made later needs a watch of its own.
#[tokio::test(flavor = "multi_thread")]
async fn it_does_where_each_folder_is_watched_by_itself() {
    tells(Asks::Each).await;
}

/// Whoever listens is woken for the first one, and for the others only once
/// all of them are left alone.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_right_after_another_is_known_of_and_wakes_nobody() {
    let g = Garden::new();
    let (quiet, most) = (LONG, LONG);
    let timing = Timing {
        quiet,
        most,
        ..told_only()
    };
    let watch = FileWatch::start(vec![g.place()], timing);
    let mut heard = watch.heard();
    next(&mut heard, 0).await;
    let more = Duration::from_millis(400);
    for n in 0..400 {
        g.put("awake.md", &n.to_string());
        if let Ok(Ok(_)) = timeout(more, heard.wait_for(|s| s.stirs == 1)).await {
            break;
        }
    }
    let mut before = watch.state().latest;
    assert_ne!(before, None, "the system never told of a change");
    // It can tell of the same one twice.
    loop {
        tokio::time::sleep(more).await;
        match watch.state().latest {
            now if now == before => break,
            now => before = now,
        }
    }
    g.put("plan.md", "two");
    let known = async {
        while watch.state().latest == before {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    timeout(LONG, known).await.expect("it was never known of");
    assert_eq!(watch.state().stirs, 1);
    assert!(!heard.has_changed().unwrap());
}

/// A build writes thousands of files there, and none of them is ever sent.
#[tokio::test(flavor = "multi_thread")]
async fn an_ignored_folder_wakes_nothing() {
    let g = Garden::new();
    let watch = FileWatch::by(vec![g.place()], told_only(), Asks::Trees);
    let mut heard = watch.heard();
    let mut seen = awake(&g, &mut heard).await;
    seen = settled(&mut heard, seen).await;
    for n in 0..20 {
        g.put(&format!("target/debug/{n}.o"), "built");
    }
    fs::create_dir(g.root().join("target/more")).unwrap();
    // Told in order: by the time this shows, those would have.
    g.put("plan.md", "two");
    seen = next(&mut heard, seen).await;
    let state = watch.state();
    assert_eq!(state.changes, seen, "only the file that counts");
}

/// Rules that go by what is beside a folder mean something only once a
/// look has read it.
#[test]
fn a_look_reads_the_rules_by_what_is_there() {
    let g = Garden::new();
    g.put("Cargo.toml", "[package]");
    let conditional = Conditional::new("target/", "Cargo.toml");
    let spec = IgnoreSpec {
        conditional: vec![conditional],
        ..Default::default()
    };
    let rules = Matcher::new(&spec).unwrap();
    assert!(!rules.leaves_out("target/debug", true));
    let place = Place {
        root: g.root(),
        rules,
    };
    let found = look(vec![place], Reads::Files);
    assert!(found.places[0].rules.leaves_out("target/debug", true));
    let folders: Vec<_> = found
        .folders
        .iter()
        .map(|f| f.file_name().unwrap())
        .collect();
    assert_eq!(folders, ["notes"]);
}

#[test]
fn a_look_tells_another_folder_from_the_same_one() {
    let g = Garden::new();
    // By either way of reading, which say the same of files that are closed.
    let digest = || {
        let by = |reads| look(vec![g.place()], reads).digest.unwrap();
        let (files, lists) = (by(Reads::Files), by(Reads::Lists));
        assert_eq!(files, lists);
        files
    };
    let first = digest();
    g.put("target/debug/new.o", "ignored");
    assert_eq!(digest(), first);
    g.put("plan.md", "longer than before");
    let second = digest();
    assert_ne!(second, first);
    fs::remove_file(g.root().join("notes/a.md")).unwrap();
    assert_ne!(digest(), second);
}

/// What costs most is done least often, but not never.
#[test]
fn files_are_opened_the_less_often_the_longer_that_takes() {
    let usual = Timing::default();
    let after = |ms| usual.closely(Duration::from_millis(ms)).as_secs();
    // About 1,000, 10,000 and 50,000 files on Windows.
    assert_eq!([after(55), after(550), after(5_000)], [60, 275, 600]);
}

/// As a log is written. Windows tells nobody of that before the program
/// closes the file.
#[tokio::test(flavor = "multi_thread")]
async fn a_look_finds_what_is_written_to_a_file_that_stays_open() {
    use std::io::Write;
    let g = Garden::new();
    let timing = Timing {
        look: Duration::from_millis(50),
        ..told_only()
    };
    let watch = FileWatch::by(vec![g.place()], timing, Asks::Trees);
    let mut heard = watch.heard();
    let mut seen = awake(&g, &mut heard).await;
    seen = settled(&mut heard, seen).await;
    let plan = g.root().join("plan.md");
    let mut open = fs::File::options().append(true).open(&plan).unwrap();
    // Whatever else looks at the file brings its folder's list up to date.
    for _ in 0..100 {
        open.write_all(b" and more").unwrap();
        seen = next(&mut heard, seen).await;
        if !cfg!(windows) || watch.state().behind > 0 {
            return;
        }
    }
    panic!("it never said that the list is behind");
}

/// A folder the system can't watch, as on some network drives: it is
/// noticed all the same, if a little later.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_nothing_tells_of_is_looked_at() {
    let g = Garden::new();
    let often = Timing {
        often: Duration::from_millis(100),
        ..told_only()
    };
    let watch = FileWatch::by(vec![g.place()], often, Asks::Nothing);
    let mut heard = watch.heard();
    let mut seen = next(&mut heard, 0).await;
    assert_eq!(watch.state().slow, Some(Slow::Untold));
    for text in ["longer", "longer again"] {
        g.put("plan.md", text);
        seen = next(&mut heard, seen).await;
    }
}
