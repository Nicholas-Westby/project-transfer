//! How a command's output is handed on: in pieces of bounded length, and
//! no faster than it is read.
#![cfg(unix)]

use super::ahead::Waiting;
use super::tests::{HANGS, code, collect};
use super::*;
use std::sync::mpsc;
use std::time::Duration;

/// Until its output closed, which is when the window shows that it ended:
/// a program it left behind may still print. Counted before the end is
/// told, or a slow reader would add to it.
#[test]
fn a_run_takes_until_nothing_of_it_can_print_any_more() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    let began = std::time::Instant::now();
    run("sleep 0.4 & exit 0", dir.path(), &[], tx).unwrap();
    let got = collect(&rx, HANGS);
    let all = began.elapsed();
    let Some(CommandOutput::Exited { took, .. }) = got.last() else {
        panic!("{got:?}");
    };
    assert!(*took >= Duration::from_millis(400), "{took:?}");
    assert!(*took <= all, "{took:?} of {all:?}");
}

/// What the command printed, without what came as errors: the login shell
/// that runs it may add a line of its own there on a busy computer (a
/// start-up file whose fork fails at the user's process limit), which is
/// no part of what these tests count.
fn texts(got: &[CommandOutput]) -> Vec<&str> {
    let (errors, printed): (Vec<_>, Vec<_>) = got
        .iter()
        .filter_map(|o| match o {
            CommandOutput::Line { stderr, text, .. } => Some((*stderr, text.as_str())),
            _ => None,
        })
        .partition(|(stderr, _)| *stderr);
    if !errors.is_empty() {
        // Shown only when a test fails, which is when it is wanted.
        eprintln!("printed as errors: {errors:?}");
    }
    printed.into_iter().map(|(_, text)| text).collect()
}

/// Output without line ends would otherwise be held whole, however long.
#[test]
fn a_line_that_never_ends_arrives_in_pieces() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    let line = format!(
        "head -c {} /dev/zero | tr '\\0' x; echo; echo after",
        MAX_LINE * 2 + 5
    );
    run(&line, dir.path(), &[], tx).unwrap();
    let got = collect(&rx, HANGS);
    let lens: Vec<usize> = texts(&got).iter().map(|t| t.len()).collect();
    assert_eq!(lens, [MAX_LINE, MAX_LINE, 5, 5], "then `after`");
    assert_eq!(texts(&got).last(), Some(&"after"));
}

#[test]
fn a_line_as_long_as_a_piece_leaves_no_empty_line_behind() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    let line = format!("head -c {MAX_LINE} /dev/zero | tr '\\0' x; echo; echo; echo after");
    run(&line, dir.path(), &[], tx).unwrap();
    let got = collect(&rx, HANGS);
    let lens: Vec<usize> = texts(&got).iter().map(|t| t.len()).collect();
    assert_eq!(
        lens,
        [MAX_LINE, 0, 5],
        "the empty line is the second echo's"
    );
}

/// Reads the rest of what a command printed, from now on.
fn read(rx: Waiting) -> Vec<CommandOutput> {
    let (tx, all) = mpsc::channel();
    std::thread::spawn(move || rx.into_iter().all(|out| tx.send(out).is_ok()));
    collect(&all, HANGS)
}

/// What a remote run rests on: past some, output nobody reads yet stays in
/// the command, not in this app's memory.
#[test]
fn a_command_waits_for_a_reader_that_falls_behind() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = ahead();
    run("seq 1 200000; touch printed", dir.path(), &[], tx).unwrap();
    std::thread::sleep(Duration::from_millis(700));
    assert!(
        !dir.path().join("printed").exists(),
        "it printed over a megabyte with nobody reading"
    );
    let got = read(rx);
    assert_eq!(code(&got), Some(0));
    let printed = texts(&got);
    // Every line and in order, so that one lost, doubled or cut says where.
    let mut numbered = printed.iter().zip(1..);
    let off = numbered.find(|(text, n)| **text != n.to_string());
    assert_eq!(
        off,
        None,
        "the first of {} lines out of place",
        printed.len()
    );
    assert_eq!(printed.len(), 200_000);
    assert!(dir.path().join("printed").exists());
}
