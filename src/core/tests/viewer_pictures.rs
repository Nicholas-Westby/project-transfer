//! Pictures in the file viewer: read whole from the other computer, or as a
//! still that computer makes, and what an older version of it still shows.

use super::viewer::{ask, pushed_then_changed, shown};
use super::*;
use crate::core::viewer::copy_there;
use crate::model::Direction;
use crate::net::Connection;
use crate::net::test_support::answering;
use crate::pictures::{Picture, Verdict, png_within, samples};
use crate::protocol::{MAX_PART, Request, Response};
use crate::viewer::media::{MOST_THERE, Why};
use crate::viewer::{Body, Copies, FileAsk, Got, Opener, Pane};
use image::{ImageFormat, Rgba, RgbaImage};

/// A bitmap, which keeps every pixel as it is, `wide` by 500. `spot` is a
/// square of another colour at the pixel 40, 40.
fn plan(wide: u32, spot: bool) -> Vec<u8> {
    let image = RgbaImage::from_fn(wide, 500, |x, y| {
        let marked = spot && (40..60).contains(&x) && (40..60).contains(&y);
        match marked {
            true => Rgba([250, 250, 250, 255]),
            false => Rgba([(x / 4) as u8, (y / 4) as u8, 40, 255]),
        }
    });
    samples::stored(&image, ImageFormat::Bmp)
}

fn picture(pane: &Pane) -> &Picture {
    match &pane.body {
        Body::Picture(picture) => picture,
        other => panic!("expected a picture, got {other:?}"),
    }
}

/// Both are larger than the start of a file that is read of a text.
#[test]
fn a_picture_comes_whole_from_the_other_computer_and_is_compared() {
    let (a, b, p) = pushed_then_changed();
    let b_root = b.core.state().projects[0].folders[0].local_path.clone();
    let a_root = p.folders[0].local_path.clone().unwrap();
    std::fs::write(a_root.join("plan.bmp"), plan(800, true)).unwrap();
    std::fs::write(b_root.unwrap().join("plan.bmp"), plan(800, false)).unwrap();
    let mut plan = ask(&b, &p);
    plan.rel = "plan.bmp".into();
    a.act(Action::OpenFile(plan));
    let s = shown(&a);
    for pane in [&s.here, &s.there] {
        let picture = picture(pane.as_ref().unwrap().as_ref().unwrap());
        assert_eq!(picture.facts(), "800 × 500 BMP");
        assert!(picture.whole());
    }
    let found = s.compared.as_ref().unwrap();
    assert_eq!((found.verdict, found.places.len()), (Verdict::Differ, 1));
}

/// Studio's copy of `plan.bmp`, asked for over `conn`.
async fn copy(mut conn: Connection) -> Got {
    let ask = FileAsk {
        peer: uuid::Uuid::from_u128(1),
        project: uuid::Uuid::from_u128(2),
        folder: uuid::Uuid::from_u128(3),
        local_root: "/nowhere".into(),
        rel: "plan.bmp".into(),
        copies: Copies::There,
        opener: Opener::Preview(Direction::Pull),
    };
    copy_there(&mut conn, &ask).await.unwrap()
}

/// What Studio says of itself, whose version sends pictures or is older.
fn status(pictures: bool) -> (serde_json::Value, Vec<u8>) {
    let allows = crate::model::Permissions::default();
    let mut status = serde_json::json!({"allows": allows, "projects": []});
    if pictures {
        status["pictures"] = true.into();
    }
    (serde_json::json!({ "Status": status }), Vec::new())
}

/// `answer` and the bytes after it.
fn with(answer: Response, bytes: Vec<u8>) -> (serde_json::Value, Vec<u8>) {
    (serde_json::to_value(answer).unwrap(), bytes)
}

/// The start of a file of `size` bytes, which is `bytes`.
fn start(size: u64, bytes: &[u8]) -> (serde_json::Value, Vec<u8>) {
    let part = Response::FilePart {
        size,
        mtime_ms: 1,
        len: bytes.len() as u64,
    };
    with(part, bytes.to_vec())
}

/// A picture shows where the start of its file is all of it.
#[tokio::test]
async fn an_older_version_shows_what_the_start_of_a_file_does() {
    for (wide, why) in [(40, None), (800, Some(Why::Older))] {
        let file = plan(wide, false);
        let conn = answering(move |asked| match asked {
            Request::ReadFile { from: 0, .. } => {
                let sent = file.len().min(MAX_PART as usize);
                start(file.len() as u64, &file[..sent])
            }
            Request::Status => status(false),
            other => panic!("an older version was asked for {other:?}"),
        });
        match (copy(conn).await.pane.body, why) {
            (Body::Picture(picture), None) => assert!(picture.whole()),
            (Body::Unshown(what), Some(why)) => {
                assert_eq!((what.kind.unwrap().name, what.why), ("BMP", why));
            }
            (body, _) => panic!("{body:?}"),
        }
    }
}

#[tokio::test]
async fn a_still_stands_for_what_is_too_much_to_send() {
    let whole = Picture::read(&plan(300, true)).unwrap();
    let png = png_within(&whole, MAX_PART as usize).unwrap();
    let still = |sides, png: Vec<u8>| {
        answering(move |asked| match asked {
            Request::ReadFile { .. } => start(MOST_THERE + 1, &plan(800, false)[..60]),
            Request::ReadStill { .. } => {
                let still = Response::Still {
                    sides,
                    cut_short: false,
                    len: png.len() as u64,
                };
                with(still, png.clone())
            }
            Request::Status => status(true),
            other => panic!("asked for {other:?}"),
        })
    };
    let got = copy(still(Some([3_000, 5_000]), png)).await;
    let shows = picture(&got.pane);
    assert_eq!(shows.facts(), "3000 × 5000 BMP");
    assert!(!shows.whole(), "it isn't all of the file");
    assert_eq!(shows.pixels, whole.pixels);
    // Nothing, and what no version would send: no picture, or a huge one.
    let huge = samples::png_that_says(4_000, 9);
    for sent in [Vec::new(), b"seeds".to_vec(), huge] {
        let got = copy(still(None, sent)).await;
        let Body::Unshown(what) = got.pane.body else {
            panic!("something shows");
        };
        assert_eq!(what.why, Why::TooLarge);
    }
}
