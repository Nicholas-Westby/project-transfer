//! What one goes by changes while it goes on: the folder in a place, or what
//! the rules mean by what is in it.

use super::root::{Root, Since, since};
use super::tests::*;
use super::*;
use crate::ignore_rules::{Conditional, IgnoreSpec};
use std::fs;

/// As a program does that writes all of it anew, or someone who puts a copy
/// back. What the system tells is of the folder that was there.
async fn made_anew(asks: Asks) {
    let g = Garden::new();
    let timing = Timing {
        often: Duration::from_millis(50),
        ..told_only()
    };
    let watch = FileWatch::by(vec![g.place()], timing, asks);
    let mut heard = watch.heard();
    let mut seen = awake(&g, &mut heard).await;
    seen = settled(&mut heard, seen).await;
    for old in ["first", "second"] {
        fs::rename(g.root(), g.dir.path().join(old)).unwrap();
        g.put("plan.md", "one");
        g.put("notes/a.md", "a");
        seen = next(&mut heard, seen).await;
        seen = settled(&mut heard, seen).await;
        g.put("notes/a.md", old);
        seen = next(&mut heard, seen).await;
        assert_eq!(watch.state().slow, None);
        seen = settled(&mut heard, seen).await;
        // Nothing of the old one counts any more.
        fs::write(g.dir.path().join(old).join("plan.md"), "two").unwrap();
        assert_eq!(settled(&mut heard, seen).await, seen);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_is_made_anew_is_watched_again() {
    made_anew(Asks::Trees).await;
    // Windows renames no folder while one in it is watched by itself.
    if !cfg!(windows) {
        made_anew(Asks::Each).await;
    }
}

/// Linux often gives the next folder the number of the one that just went.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_is_removed_and_made_again_at_once_is_watched() {
    let g = Garden::new();
    let timing = Timing {
        often: Duration::from_millis(50),
        ..told_only()
    };
    let asks = if cfg!(windows) {
        Asks::Trees
    } else {
        Asks::Each
    };
    let watch = FileWatch::by(vec![g.place()], timing, asks);
    let mut heard = watch.heard();
    let mut seen = awake(&g, &mut heard).await;
    for round in ["first", "second"] {
        seen = settled(&mut heard, seen).await;
        fs::remove_dir_all(g.root()).unwrap();
        // Windows keeps a removed folder's name until everybody let go of it.
        while fs::create_dir(g.root()).is_err() {
            std::thread::sleep(Duration::from_millis(5));
        }
        seen = next(&mut heard, seen).await;
        seen = settled(&mut heard, seen).await;
        g.put("plan.md", round);
        seen = next(&mut heard, seen).await;
        assert_eq!(watch.state().slow, None);
    }
}

/// As with a network drive: the same folder is back, and the system has
/// given up on it meanwhile.
#[test]
fn a_folder_that_was_away_counts_as_another_one() {
    let folder = |n| Root::Folder(Some((1, n)));
    let mut before = vec![folder(1), folder(2)];
    let mut now = |now: [Root; 2]| since(&mut before, &now);
    assert_eq!(now([folder(1), folder(2)]), Since::AsBefore);
    assert_eq!(now([folder(1), folder(3)]), Since::Another);
    assert_eq!(now([Root::Nothing, folder(2)]), Since::Gone);
    assert_eq!(now([Root::Nothing, folder(2)]), Since::AsBefore, "still");
    assert_eq!(now([Root::Nothing, folder(3)]), Since::Another);
    assert_eq!(now([folder(1), Root::Nothing]), Since::Another);
    // Not every disk has numbers.
    let mut before = vec![Root::Folder(None)];
    let mut now = |now| since(&mut before, &[now]);
    assert_eq!(now(Root::Folder(None)), Since::AsBefore);
    assert_eq!(now(Root::Nothing), Since::Gone);
    assert_eq!(now(Root::Folder(None)), Since::Another);
}

/// As with a drive that is unplugged, of which no system says anything. Here
/// the project's folder is a link, and what is watched is where that led.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_went_without_a_word_is_told_of() {
    let g = Garden::new();
    let link = g.dir.path().join("link");
    let there = || std::os::unix::fs::symlink(g.root(), &link).unwrap();
    there();
    let place = Place {
        root: link.clone(),
        ..g.place()
    };
    let timing = Timing {
        often: Duration::from_millis(50),
        ..told_only()
    };
    let asks = if cfg!(target_os = "linux") {
        Asks::Each
    } else {
        Asks::Trees
    };
    let watch = FileWatch::by(vec![place], timing, asks);
    let mut heard = watch.heard();
    let mut seen = awake(&g, &mut heard).await;
    seen = settled(&mut heard, seen).await;
    fs::remove_file(&link).unwrap();
    seen = next(&mut heard, seen).await;
    assert_eq!(settled(&mut heard, seen).await, seen, "once is enough");
    there();
    next(&mut heard, seen).await;
}

/// A drive that is away is no reason to look at the others every few seconds.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_is_away_slows_no_other_one() {
    let g = Garden::new();
    let away = g.dir.path().join("drive");
    let gone = Place {
        root: away.clone(),
        ..g.place()
    };
    let timing = Timing {
        often: Duration::from_millis(50),
        ..told_only()
    };
    let asks = if cfg!(target_os = "linux") {
        Asks::Each
    } else {
        Asks::Trees
    };
    let watch = FileWatch::by(vec![gone, g.place()], timing, asks);
    let mut heard = watch.heard();
    let mut seen = awake(&g, &mut heard).await;
    seen = settled(&mut heard, seen).await;
    assert_eq!(watch.state().slow, None);
    fs::create_dir(&away).unwrap();
    seen = next(&mut heard, seen).await;
    seen = settled(&mut heard, seen).await;
    fs::write(away.join("a.md"), "a").unwrap();
    next(&mut heard, seen).await;
}

/// `target/` counts from the moment that nothing beside it says what it is,
/// and no more once something does.
#[tokio::test(flavor = "multi_thread")]
async fn rules_go_by_what_is_there_by_now() {
    let g = Garden::new();
    g.put("Cargo.toml", "[package]");
    let spec = IgnoreSpec {
        conditional: vec![Conditional::new("target/", "Cargo.toml")],
        ..Default::default()
    };
    let place = Place {
        root: g.root(),
        rules: Matcher::new(&spec).unwrap(),
    };
    let asks = if cfg!(target_os = "linux") {
        Asks::Each
    } else {
        Asks::Trees
    };
    let watch = FileWatch::by(vec![place], told_only(), asks);
    let mut heard = watch.heard();
    let mut seen = awake(&g, &mut heard).await;
    seen = settled(&mut heard, seen).await;
    let build = |text: &str| g.put("target/debug/old.o", text);
    build("built");
    assert_eq!(settled(&mut heard, seen).await, seen);

    fs::remove_file(g.root().join("Cargo.toml")).unwrap();
    // Its own removal, and then what the rules leave out no more.
    seen = next(&mut heard, seen).await;
    seen = next(&mut heard, seen).await;
    seen = settled(&mut heard, seen).await;
    build("built again");
    seen = next(&mut heard, seen).await;

    g.put("Cargo.toml", "[package]");
    seen = next(&mut heard, seen).await;
    seen = next(&mut heard, seen).await;
    seen = settled(&mut heard, seen).await;
    build("and again");
    assert_eq!(settled(&mut heard, seen).await, seen);
}
