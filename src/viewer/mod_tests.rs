use super::media::{Unshown, Why};
use super::text::Unseen;
use super::*;
use crate::pictures::{Verdict, samples};
use crate::protocol::MAX_PART;
use image::{Rgb, RgbImage};

#[test]
fn both_texts_are_lined_up_and_a_binary_copy_is_shown_alone() {
    let fetched = |bytes: &[u8]| {
        Some(Ok(FilePart {
            size: bytes.len() as u64,
            mtime_ms: 5,
            bytes: bytes.to_vec(),
        }))
    };
    let s = Shown::build(fetched(b"a\nb\n"), fetched(b"a\r\nc\r\n"));
    assert_eq!(s.rows.len(), 2);
    assert!(!s.rows[0].differs && s.rows[1].differs);
    let s = Shown::build(fetched(b"a\n"), fetched(b"\x00\x01"));
    assert!(s.rows.is_empty());
    let nothing = Unshown {
        kind: None,
        why: Why::NoPicture,
    };
    assert_eq!(s.there.unwrap().unwrap().body, Body::Unshown(nothing));
    let s = Shown::build(fetched(b"a\n"), Some(Err("Desk is away.".into())));
    assert!(s.rows.is_empty());
    assert_eq!(s.there, Some(Err("Desk is away.".into())));
}

#[test]
fn matching_lines_are_marked_alike() {
    let part = |bytes: &[u8]| {
        Some(Ok(FilePart {
            size: bytes.len() as u64,
            mtime_ms: 5,
            bytes: bytes.to_vec(),
        }))
    };
    let alike = |a: &[u8], b: &[u8]| Shown::build(part(a), part(b)).alike;
    let last = Unseen {
        endings: false,
        mark: false,
        last: true,
    };
    assert_eq!(alike(b"a\nb\n", b"a\nb"), Some(Alike::Lines(last)));
    assert_eq!(alike(b"a\n", b"a\n"), Some(Alike::Bytes));
    assert_eq!(alike(b"a\n", b"b\n"), None);
    assert_eq!(alike(b"a\n", b"\x00\x01"), None);
}

#[test]
fn lines_past_where_a_cut_copy_stops_are_not_marked() {
    let lf: String = (0..80_000).map(|i| format!("line number {i}\n")).collect();
    let crlf = lf.replace('\n', "\r\n");
    let cut = |s: &str| {
        Some(Ok(FilePart {
            size: s.len() as u64,
            mtime_ms: 5,
            bytes: s.as_bytes()[..MAX_PART as usize].to_vec(),
        }))
    };
    let s = Shown::build(cut(&lf), cut(&crlf));
    assert!(s.rows.iter().all(|r| !r.differs));
    assert!(matches!(s.alike, Some(Alike::Lines(_))));
    // A copy read whole still shows the line only it has.
    let whole = b"line number 0\nline number 1\nextra\n";
    let read = Some(Ok(FilePart {
        size: whole.len() as u64,
        mtime_ms: 5,
        bytes: whole.to_vec(),
    }));
    let s = Shown::build(cut(&lf), read);
    assert!(s.rows.iter().any(|r| r.right == Some(2) && r.differs));
}

#[test]
fn a_complete_line_at_the_read_limit_is_never_a_partial_match() {
    let part = |bytes: &[u8]| {
        Some(Ok(FilePart {
            size: 200,
            mtime_ms: 5,
            bytes: bytes.to_vec(),
        }))
    };
    for (line, differs) in [
        ("seed\n", true),
        ("seed\r\n", true),
        ("seed\r", true),
        ("seed", false),
    ] {
        let here = part(line.as_bytes());
        let there = part(b"seeds\n");
        for (a, b) in [(here.clone(), there.clone()), (there, here)] {
            let shown = Shown::build(a, b);
            assert_eq!(shown.rows[0].differs, differs, "{line:?}");
            assert_eq!(shown.alike.is_none(), differs, "{line:?}");
        }
    }
    for full in ["seed\n", "seed\rbed\n"] {
        let shown = Shown::build(part(b"seed\r"), part(full.as_bytes()));
        assert!(!shown.rows[0].differs, "{full:?}");
    }
}

#[test]
fn a_cut_line_that_already_differs_stays_marked() {
    // One line longer than the part read, as minified code or a source map
    // often is.
    let long = "a".repeat(MAX_PART as usize + 10);
    let mut early = long.clone();
    early.replace_range(10..11, "b");
    let more = format!("abc\n{long}");
    let part = |s: &str| {
        let read = s.len().min(MAX_PART as usize);
        Some(Ok(FilePart {
            size: s.len() as u64,
            mtime_ms: 5,
            bytes: s.as_bytes()[..read].to_vec(),
        }))
    };
    // Against a cut copy, against a copy read whole that is the line's
    // start, and past the end of a copy read whole.
    let pairs = [
        ("cut", long.as_str(), early.as_str()),
        ("its start", long.as_str(), "aaa\n"),
        ("past the end", more.as_str(), "abc\n"),
    ];
    for (what, here, there) in pairs {
        let s = Shown::build(part(here), part(there));
        assert!(s.rows.last().is_some_and(|r| r.differs), "{what}");
        assert_eq!(s.alike, None, "{what}");
    }
}

#[test]
fn a_difference_past_where_a_line_is_cut_is_told() {
    let line = "word ".repeat(text::LONGEST / 5);
    let part = |text: String| {
        Some(Ok(FilePart {
            size: text.len() as u64,
            mtime_ms: 5,
            bytes: text.into_bytes(),
        }))
    };
    let past = |a: String, b: String| {
        let shown = Shown::build(part(a), part(b));
        assert!(!shown.differences.is_empty());
        shown.past_cut
    };
    assert!(past(format!("{line}end"), format!("{line}END")));
    // Also after one that is in sight.
    assert!(past(format!("old {line}end"), format!("new {line}END")));
    assert!(!past(format!("old {line}end"), format!("new {line}end")));
    assert!(!past(format!("{line}end"), format!("{line}end\nmore")));
    assert!(!past("old".into(), "new".into()));
}

#[test]
fn two_pictures_are_compared_and_a_picture_beside_a_text_is_not() {
    let part = |bytes: &[u8]| {
        Some(Ok(FilePart {
            size: bytes.len() as u64,
            mtime_ms: 5,
            bytes: bytes.to_vec(),
        }))
    };
    let bed = RgbImage::from_pixel(40, 30, Rgb([30, 120, 40]));
    let mut other = bed.clone();
    other.put_pixel(20, 10, Rgb([250, 240, 230]));
    let [bed, other] = [bed, other].map(|image| samples::png(&image));
    let shown = Shown::build(part(&bed), part(&other));
    assert_eq!(shown.compared.unwrap().verdict, Verdict::Differ);
    assert_eq!(shown.alike, None);
    let shown = Shown::build(part(&bed), part(&bed));
    assert_eq!(shown.compared.unwrap().verdict, Verdict::Same);
    assert_eq!(shown.alike, Some(Alike::Bytes));
    let shown = Shown::build(part(&bed), part(b"beds\n"));
    assert_eq!((shown.compared, shown.alike), (None, None));
    assert!(shown.rows.is_empty());
}
