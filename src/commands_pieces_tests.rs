//! Output cut into pieces, read back from memory: whatever the cut falls
//! on, putting the pieces together gives what was printed.

use super::*;
use std::io::{BufReader, Read};

/// Hands on one byte at a time, as a pipe may.
struct Trickle<'a>(&'a [u8]);

impl Read for Trickle<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let Some((first, rest)) = self.0.split_first() else {
            return Ok(0);
        };
        buf[0] = *first;
        self.0 = rest;
        Ok(1)
    }
}

/// The pieces of `printed`, read all at once and a byte at a time, which
/// must come to the same.
fn pieces(printed: &[u8]) -> Vec<(String, bool)> {
    let read = |from: &mut dyn BufRead| {
        let mut all = Pieces::new(from);
        let mut got = Vec::new();
        while let Some(p) = all.next() {
            got.push((p.text, p.open));
        }
        got
    };
    let whole = read(&mut BufReader::new(printed));
    let trickled = read(&mut BufReader::with_capacity(1, Trickle(printed)));
    assert_eq!(whole, trickled, "it depends on how the bytes arrive");
    whole
}

/// The output as the pieces say it was printed.
fn joined(pieces: &[(String, bool)]) -> String {
    let mut all = String::new();
    for (text, open) in pieces {
        all.push_str(text);
        if !open {
            all.push('\n');
        }
    }
    all
}

fn shape(pieces: &[(String, bool)]) -> Vec<(usize, bool)> {
    pieces.iter().map(|(t, open)| (t.len(), *open)).collect()
}

#[test]
fn each_line_is_a_piece_without_its_line_end() {
    let got = pieces(b"one\n\ntwo\r\nthree\n");
    let lines: Vec<(&str, bool)> = got.iter().map(|(t, o)| (t.as_str(), *o)).collect();
    assert_eq!(
        lines,
        [
            ("one", false),
            ("", false),
            ("two", false),
            ("three", false)
        ]
    );
}

#[test]
fn output_that_ends_without_a_line_end_says_so() {
    let got = pieces(b"one\ntwo");
    assert_eq!(got, [("one".into(), false), ("two".into(), true)]);
    assert_eq!(joined(&got), "one\ntwo");
    assert_eq!(pieces(b""), []);
}

#[test]
fn a_line_too_long_comes_in_pieces_that_say_it_goes_on() {
    let mut printed = vec![b'x'; MAX_LINE * 2 + 5];
    printed.extend(b"\nafter\n");
    let got = pieces(&printed);
    assert_eq!(
        shape(&got),
        [(MAX_LINE, true), (MAX_LINE, true), (5, false), (5, false)]
    );
    assert_eq!(joined(&got).as_bytes(), printed);
}

/// The end of a line is never a piece of its own: it would show as an
/// empty line that was not printed.
#[test]
fn a_line_that_ends_where_it_would_be_cut_is_one_whole_piece() {
    for end in ["\n", "\r\n"] {
        let mut printed = vec![b'x'; MAX_LINE];
        printed.extend(end.as_bytes());
        printed.extend(b"\nafter\n");
        let got = pieces(&printed);
        assert_eq!(
            shape(&got),
            [(MAX_LINE, false), (0, false), (5, false)],
            "{end:?}"
        );
    }
    // A `\r` there that ends nothing is text like any other.
    let mut printed = vec![b'x'; MAX_LINE];
    printed.extend(b"\rmore\n");
    let got = pieces(&printed);
    assert_eq!(shape(&got), [(MAX_LINE, true), (5, false)]);
    assert_eq!(got[1].0, "\rmore");
}

#[test]
fn a_character_the_cut_falls_inside_goes_whole_to_the_next_piece() {
    for (ch, before) in [
        ("é", 1),
        ("€", 1),
        ("€", 2),
        ("🙂", 1),
        ("🙂", 2),
        ("🙂", 3),
    ] {
        // `before` bytes of the character are all the first piece has room for.
        let mut printed = "x".repeat(MAX_LINE - before);
        printed.push_str(ch);
        printed.push_str("tail\n");
        let got = pieces(printed.as_bytes());
        assert_eq!(joined(&got), printed, "{ch} with {before} before the cut");
        assert_eq!(shape(&got)[0], (MAX_LINE - before, true));
        assert!(!joined(&got).contains('\u{FFFD}'));
    }
}

#[test]
fn bytes_that_are_not_text_are_marked_and_never_held_back_for_good() {
    // Starts of characters that never finish, up to the very end.
    let got = pieces(&vec![0xF0; MAX_LINE + 2]);
    let marks: usize = got.iter().map(|(t, _)| t.chars().count()).sum();
    assert_eq!(marks, MAX_LINE + 2);
    assert!(got.iter().all(|(t, _)| t.chars().all(|c| c == '\u{FFFD}')));
    assert!(got.last().unwrap().1, "it ended without a line end");
}

/// Carriage returns before a line end or at the very end are dropped, and
/// any others are text, wherever among them a piece is cut.
#[test]
fn carriage_returns_fare_the_same_wherever_the_cut_falls() {
    let x = |n: usize| "x".repeat(n);
    for (printed, expected) in [
        // One of three before a line end is the last byte of a piece.
        (
            x(MAX_LINE - 1) + "\r\r\r\nafter\n",
            x(MAX_LINE - 1) + "\nafter\n",
        ),
        (
            x(MAX_LINE - 1) + "\r\nafter\n",
            x(MAX_LINE - 1) + "\nafter\n",
        ),
        // The output ends in one, where a piece is full or just after.
        (x(MAX_LINE - 1) + "\r", x(MAX_LINE - 1)),
        (x(MAX_LINE) + "\r", x(MAX_LINE)),
        // Text follows, so they are text.
        (
            x(MAX_LINE - 2) + "\r\rmore\n",
            x(MAX_LINE - 2) + "\r\rmore\n",
        ),
    ] {
        let got = pieces(printed.as_bytes());
        let (was, at) = (joined(&got), printed.len() - MAX_LINE.min(printed.len()));
        assert!(
            was == expected,
            "after the cut came {:?}, and the pieces were {:?}",
            &printed[printed.len() - at..],
            shape(&got)
        );
    }
}
