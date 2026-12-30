use super::*;
use crate::pictures::samples::{quarters, stored, video};
use crate::pictures::{MAX_PIXELS, kind};
use image::ImageFormat;

fn read(name: &str, bytes: &[u8]) -> Preview {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    Preview::of_file(&path, Ask::USER)
}

fn text(p: &Preview) -> &Excerpt {
    let Look::Text(e) = &p.look else {
        panic!("no text")
    };
    e
}

/// Reading it would have the folder's program fetch it.
#[cfg(windows)]
#[test]
fn a_file_that_a_cloud_folder_keeps_online_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = kept_online(dir.path().join("notes.md"), b"Ready");
    let shown = Preview::of_file(&path, Ask::USER);
    assert!(matches!(shown.look, Look::Online));
    assert_eq!(shown.size, 5);
}

#[test]
fn a_text_shows_line_by_line_however_its_lines_end() {
    let p = read(
        "notes.md",
        b"\xef\xbb\xbf# Notes\r\nReady\n\nTell the others",
    );
    let e = text(&p);
    assert_eq!(e.text, "# Notes\nReady\n\nTell the others");
    assert_eq!((e.lines, e.cut), (Some(4), false));
    assert_eq!(p.size, 34);
    let empty = read("empty.txt", b"");
    assert_eq!(text(&empty).text, "");
    assert_eq!(text(&empty).lines, Some(0));
}

/// A line longer than all that shows is cut too, and not in the middle of a
/// character.
#[test]
fn a_long_text_is_cut_and_says_so() {
    let many = "one more line\n".repeat(IN_A_SHEET.lines + 7);
    let p = read("log.txt", many.as_bytes());
    let e = text(&p);
    assert_eq!(e.text.lines().count(), IN_A_SHEET.lines);
    assert_eq!((e.lines, e.cut), (Some(IN_A_SHEET.lines + 7), true));

    let long = "é".repeat(IN_A_SHEET.text);
    let p = read("long.txt", long.as_bytes());
    let e = text(&p);
    assert!(e.cut && e.text.len() < IN_A_SHEET.text);
    assert!(e.text.len() > IN_A_SHEET.text - 4);
    assert!(e.text.chars().all(|c| c == 'é'));

    // Only its start is read, so nobody counts its lines.
    let huge = "a line of a log that goes on\n".repeat(60_000);
    let e = read("huge.log", huge.as_bytes());
    assert_eq!((text(&e).lines, text(&e).cut), (None, true));
}

#[test]
fn a_picture_shows_small_and_keeps_its_size() {
    let image = quarters(
        [2_000, 500],
        [[200, 30, 30], [30, 200, 30], [30, 30, 200], [9; 3]],
    );
    let p = read("chart.png", &stored(&image, ImageFormat::Png));
    let Look::Picture(shown) = &p.look else {
        panic!("no picture")
    };
    assert_eq!(shown.pixels.largest().resolution(), [1_024, 256]);
    assert_eq!(shown.facts(), "2000 × 500 PNG");
    let kept = p.for_history();
    let Look::Picture(shown) = &kept.look else {
        panic!("no picture")
    };
    assert_eq!(shown.pixels.largest().resolution(), [512, 128]);
    assert_eq!(shown.facts(), "2000 × 500 PNG");
    let red = shown.pixels.largest().pixels()[0];
    assert_eq!(red.to_array(), [200, 30, 30, 255]);
    assert!(kept.bytes() < p.bytes() / 2);
}

#[test]
fn the_history_keeps_less_of_a_text() {
    let many = "one more line\n".repeat(2_000);
    let p = read("log.txt", many.as_bytes());
    assert!(!text(&p).cut);
    let kept = p.for_history();
    let e = text(&kept);
    assert_eq!(e.text.lines().count(), IN_THE_HISTORY.lines);
    assert_eq!((e.lines, e.cut), (Some(2_000), true));
    assert_eq!(kept.size, p.size);
    // One that fits stays as it is.
    let short = read("notes.md", b"Ready\n\n");
    assert_eq!(short.for_history(), short);
}

#[test]
fn what_shows_nothing_says_what_it_is() {
    let zip = read("all.zip", b"PK\x03\x04\x14\0\0\0\0\0");
    let Look::Nothing(what) = &zip.look else {
        panic!("it shows")
    };
    assert_eq!(what.kind.map(|k| k.name), Some("ZIP archive"));
    let image = quarters([64, 64], [[90; 3]; 4]);
    let broken = &stored(&image, ImageFormat::Png)[..60];
    let Look::Nothing(what) = read("half.png", broken).look else {
        panic!("it shows")
    };
    assert_eq!(what.why, Why::Damaged);
}

#[test]
fn a_file_that_is_gone_or_a_folder_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let gone = Preview::of_file(&dir.path().join("gone.txt"), Ask::USER);
    assert!(matches!(gone.look, Look::Failed(_)));
    let folder = Preview::of_file(dir.path(), Ask::USER);
    assert!(matches!(folder.look, Look::Failed(why) if why == "it isn't a file"));
}

/// Only the app itself reads what another computer sent before its user has
/// looked at it, and no part of the system.
#[test]
fn a_video_has_no_still_without_its_file() {
    let bytes = video::mov(&quarters([64, 64], [[90; 3]; 4]));
    let part = FilePart {
        size: bytes.len() as u64,
        mtime_ms: 0,
        bytes,
    };
    let Look::Nothing(what) = Preview::of_part(part, MAX_PIXELS).look else {
        panic!("it shows")
    };
    assert_eq!(what.kind.map(|k| k.name), Some("QuickTime video"));
}

/// Its file is gone by the time anybody looks at a history.
#[test]
fn nothing_in_a_history_waits_for_a_still() {
    let video = |why| Preview {
        size: 900,
        look: Look::Nothing(Unshown {
            kind: Some(kind::MP4),
            why,
        }),
    };
    for why in [Why::Unasked, Why::Late] {
        assert!(video(why).lacks_still());
        assert_eq!(video(why).for_history(), video(Why::NoStill));
    }
    let large = video(Why::TooLarge);
    assert_eq!(large.for_history(), large);
}

#[test]
fn a_preview_tells_a_log_nothing() {
    let p = read("notes.md", b"tok_4711");
    assert_eq!(format!("{p:?}"), "a preview");
}
