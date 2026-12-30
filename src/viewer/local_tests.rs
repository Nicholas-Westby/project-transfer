use super::super::Body;
use super::*;
use crate::model::Direction;
use crate::pictures::samples::stored;
use image::{ImageFormat, Rgba, RgbaImage};

const PAGE: Opener = Opener::Page(None);

fn read(dir: &tempfile::TempDir, rel: &str, opener: Opener) -> Result<Got, String> {
    read_local(dir.path(), rel, opener, Ask::USER)
}

fn lines(got: &Got) -> Vec<&str> {
    match &got.pane.body {
        Body::Text(text) => text.lines(),
        other => panic!("expected text, got {other:?}"),
    }
}

#[test]
fn reading_a_text_here_stops_at_the_limit_and_never_leaves_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("notes.txt"), "line one\nline two\n").unwrap();
    let got = read(&dir, "notes.txt", PAGE).unwrap();
    assert_eq!(
        (got.pane.size, got.pane.shown, got.pane.cut),
        (18, 18, false)
    );
    assert_eq!(lines(&got), ["line one", "line two"]);
    let big = vec![b'x'; MAX_PART as usize + 10];
    std::fs::write(dir.path().join("big.txt"), &big).unwrap();
    let pane = read(&dir, "big.txt", PAGE).unwrap().pane;
    assert_eq!((pane.size, pane.shown), (MAX_PART + 10, MAX_PART));
    assert!(pane.cut);
    let why = read(&dir, "../outside.txt", PAGE).unwrap_err();
    assert!(why.contains("not allowed"), "{why}");
    // Where the file was opened says how to see what changed.
    let preview = Opener::Preview(Direction::Push);
    for (opener, what) in [(PAGE, "choose Check now"), (preview, "Cancel the preview")] {
        let why = read(&dir, "gone.txt", opener).unwrap_err();
        assert!(why.contains("no longer a file here"), "{why}");
        assert!(why.contains(what), "{why}");
    }
}

/// A bitmap keeps every pixel as it is, so that this one is larger than
/// what is read of a text.
#[test]
fn a_picture_larger_than_the_start_of_a_text_is_read_whole() {
    let dir = tempfile::tempdir().unwrap();
    let image = RgbaImage::from_fn(700, 500, |x, y| Rgba([x as u8, y as u8, 9, 255]));
    let bytes = stored(&image, ImageFormat::Bmp);
    assert!(bytes.len() as u64 > MAX_PART);
    let path = dir.path().join("plan.txt");
    std::fs::write(&path, &bytes).unwrap();
    let pane = read(&dir, "plan.txt", PAGE).unwrap().pane;
    let Body::Picture(picture) = &pane.body else {
        panic!("no picture: {pane:?}");
    };
    assert_eq!(picture.facts(), "700 × 500 BMP");
    assert_eq!((pane.size, pane.cut), (bytes.len() as u64, false));
}

/// What is read of a run's files goes by how much is left for them.
#[test]
fn no_more_of_a_file_is_read_than_is_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let image = RgbaImage::from_pixel(20, 20, Rgba([9, 9, 9, 255]));
    let picture = stored(&image, ImageFormat::Bmp);
    let long = picture.len() as u64;
    let text = "one more line\n".repeat(200);
    for (name, bytes) in [("a.txt", text.as_bytes()), ("a.bmp", &picture)] {
        let path = dir.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        for most in [0, 1, 100, long - 1, long, MAX_PART] {
            let part = part_of(File::open(&path).unwrap(), most).unwrap();
            let read = part.bytes.len() as u64;
            assert_eq!(read, most.min(bytes.len() as u64), "{name}, {most}");
            assert_eq!(part.size, bytes.len() as u64);
        }
    }
}

#[test]
fn a_file_with_nothing_to_see_is_no_picture() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("seeds.zip"), b"PK\x03\x04\x00\x00").unwrap();
    let pane = read(&dir, "seeds.zip", PAGE).unwrap().pane;
    assert!(matches!(pane.body, Body::Unshown(u) if u.why == Why::NoPicture));
}

/// Next file pressed a few times would have all of them read before the one
/// that shows.
#[test]
fn a_picture_that_nobody_waits_for_any_more_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let image = RgbaImage::from_pixel(20, 10, Rgba([90, 9, 9, 255]));
    let gone = Ask {
        wanted: &|| false,
        ..Ask::USER
    };
    std::fs::write(dir.path().join("a.png"), stored(&image, ImageFormat::Png)).unwrap();
    let pane = read_local(dir.path(), "a.png", PAGE, gone).unwrap().pane;
    assert!(matches!(pane.body, Body::Unshown(u) if u.why == Why::Late));
    // Which takes no time.
    std::fs::write(dir.path().join("notes.txt"), "ready").unwrap();
    let got = read_local(dir.path(), "notes.txt", PAGE, gone).unwrap();
    assert_eq!(lines(&got), ["ready"]);
}

#[cfg(unix)]
#[test]
fn a_link_here_is_named_as_a_link_and_never_followed() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("secret.txt"), "keep out").unwrap();
    let link = |to: &std::path::Path, name: &str| {
        std::os::unix::fs::symlink(to, dir.path().join(name)).unwrap();
    };
    link(&outside.path().join("secret.txt"), "notes.txt");
    link(outside.path(), "up");
    let why = read(&dir, "notes.txt", PAGE).unwrap_err();
    assert_eq!(
        why,
        "\"notes.txt\" is a link here, not a file, so there is nothing to show."
    );
    let why = read(&dir, "up/secret.txt", PAGE).unwrap_err();
    assert!(why.contains("passes through a symbolic link"), "{why}");
}
