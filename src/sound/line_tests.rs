//! Nobody hears these tests: a player that only says what it was given
//! stands in for the speakers.

use super::super::{chime, notifications, play, testing::held};
use super::*;
use crate::notifications::Sound;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// Waits for the last sound to end and its thread with it.
fn until_empty(line: &Line) {
    let end = Instant::now() + Duration::from_secs(30);
    while line.state().playing {
        assert!(Instant::now() < end, "the line never emptied");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn the_most_important_of_what_waits_plays_first() {
    let (play, p) = held();
    let line = Line::new(play);
    line.ask(Cue::Success, b"playing");
    assert_eq!(p.next(), b"playing");
    for (cue, clip) in [
        (Cue::Info, &b"info"[..]),
        (Cue::Success, b"success"),
        (Cue::Proposal, b"proposal"),
        (Cue::Urgent, b"urgent"),
    ] {
        line.ask(cue, clip);
    }
    for clip in [&b"urgent"[..], b"proposal", b"success", b"info"] {
        p.end();
        assert_eq!(p.next(), clip);
    }
    p.end_last();
}

#[test]
fn several_of_one_kind_that_wait_are_heard_once() {
    let (play, p) = held();
    let line = Line::new(play);
    line.ask(Cue::Success, b"playing");
    assert_eq!(p.next(), b"playing");
    for clip in [&b"one"[..], b"two", b"three"] {
        line.ask(Cue::Success, clip);
    }
    p.end();
    assert_eq!(p.next(), b"three", "the latest its user picked");
    p.end_last();
}

/// The thread that played the first is gone by then.
#[test]
fn a_sound_that_comes_after_the_line_emptied_plays_too() {
    let (play, p) = held();
    let line = Line::new(play);
    for clip in [&b"first"[..], b"second"] {
        line.ask(Cue::Info, clip);
        assert_eq!(p.next(), clip);
        p.end();
        until_empty(&line);
    }
}

#[test]
fn there_is_a_moment_of_quiet_between_two_sounds() {
    let (play, p) = held();
    let line = Line::new(play);
    line.ask(Cue::Info, b"info");
    p.next();
    line.ask(Cue::Urgent, b"urgent");
    let before = Instant::now();
    p.end();
    p.next();
    assert!(before.elapsed() >= GAP);
}

#[test]
fn no_two_play_at_once_however_many_ask_together() {
    static PLAYING: AtomicUsize = AtomicUsize::new(0);
    static MOST: AtomicUsize = AtomicUsize::new(0);
    let line = Line::new(|_| {
        let now = PLAYING.fetch_add(1, Ordering::SeqCst) + 1;
        MOST.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(20));
        PLAYING.fetch_sub(1, Ordering::SeqCst);
    });
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                for cue in [Cue::Info, Cue::Success, Cue::Proposal, Cue::Urgent] {
                    line.ask(cue, b"");
                }
            });
        }
    });
    until_empty(&line);
    assert_eq!(MOST.load(Ordering::SeqCst), 1);
}

/// The one that plays isn't cut short, so it has to be over soon.
#[test]
fn an_urgent_sound_waits_under_two_seconds() {
    let clips = [Sound::Chimes, Sound::Spoken]
        .into_iter()
        .flat_map(|style| Kind::ALL.map(|kind| notifications::clip(style, kind).unwrap()));
    for clip in clips.chain([chime::wav()]) {
        let wait = play::length(clip) + GAP;
        assert!(wait < Duration::from_secs(2), "{wait:?}");
    }
}
