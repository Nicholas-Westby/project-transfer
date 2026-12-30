use super::tests::{Desk, desk};
use super::{ALL_WAIT, MAKING, STILL_WAIT, late};
use crate::pictures::{Picture, samples};
use crate::protocol::Response;
use image::ImageFormat;
use std::time::Duration;
use tokio::time::{Instant, resume, timeout};

/// A picture in the folder, called `bed.png`.
fn bed(d: &Desk) -> Vec<u8> {
    let image = image::RgbImage::from_fn(60, 40, |x, y| image::Rgb([x as u8, y as u8, 90]));
    let png = samples::png(&image);
    std::fs::write(d.dir.path().join("app/bed.png"), &png).unwrap();
    png
}

#[tokio::test]
async fn a_still_is_a_picture_of_the_file_and_a_text_has_none() {
    let mut d = desk(true).await;
    let png = bed(&d);
    let still = d.still("bed.png").await;
    let Response::Still { sides, len, .. } = still else {
        panic!("expected a still, got {still:?}");
    };
    assert_eq!(sides, Some([60, 40]));
    let sent = Picture::read(&d.bytes(len).await).unwrap();
    assert!(sent.same_as(&Picture::read(&png).unwrap()));
    let none = d.still("notes.txt").await;
    let nothing = Response::Still {
        sides: None,
        cut_short: false,
        len: 0,
    };
    assert_eq!(none, nothing);
}

/// The other computer can't tell from a still what its file lacks.
#[tokio::test]
async fn a_still_of_a_file_that_is_cut_short_says_so() {
    let mut d = desk(true).await;
    let image = samples::quarters([60, 40], [[90; 3]; 4]);
    let jpeg = samples::stored(&image, ImageFormat::Jpeg);
    let app = d.dir.path().join("app");
    std::fs::write(app.join("bed.jpg"), &jpeg).unwrap();
    std::fs::write(app.join("half.jpg"), &jpeg[..jpeg.len() - 9]).unwrap();
    for (rel, says) in [("bed.jpg", false), ("half.jpg", true)] {
        let still = d.still(rel).await;
        let Response::Still { cut_short, len, .. } = still else {
            panic!("expected a still, got {still:?}");
        };
        assert_eq!(cut_short, says, "{rel}");
        assert!(len > 0);
        d.bytes(len).await;
    }
}

/// By the same rules as the file itself.
#[tokio::test]
async fn a_still_of_what_may_not_be_read_is_refused() {
    let mut d = desk(true).await;
    std::fs::write(d.dir.path().join("secret.png"), "keep out").unwrap();
    for (rel, why) in [
        ("../secret.png", "not allowed"),
        ("missing.png", "is not a file on Desk"),
    ] {
        let Response::Refused { reason } = d.still(rel).await else {
            panic!("expected a refusal of {rel}");
        };
        assert!(reason.contains(why), "{reason}");
    }
    let mut d = desk(false).await;
    let Response::Refused { reason } = d.still("notes.txt").await else {
        panic!("expected a refusal");
    };
    assert!(reason.contains("pull"), "{reason}");
}

/// Its asker waits only so long, and would hear nothing of it after that.
#[tokio::test(start_paused = true)]
async fn a_still_whose_turn_does_not_come_is_refused_while_its_asker_waits() {
    let mut d = desk(true).await;
    bed(&d);
    let others = MAKING.acquire().await.unwrap();
    let asked = Instant::now();
    let Response::Refused { reason } = d.still("bed.png").await else {
        panic!("expected a refusal");
    };
    assert!((ALL_WAIT..STILL_WAIT).contains(&asked.elapsed()));
    let busy = "Desk is busy with pictures of other files.";
    assert!(reason.starts_with(busy), "{reason}");
    assert!(reason.ends_with("open it again in a moment."), "{reason}");
    drop(others);
    // Those of the other tests take as long as they do.
    resume();
    let still = d.still("bed.png").await;
    assert!(matches!(still, Response::Still { .. }), "{still:?}");
}

/// Of one that is always slow it is no other file that is to blame.
#[test]
fn a_still_that_is_late_says_what_took_so_long() {
    let again = "Close this and open it again in a moment.";
    let slow = format!("Making a preview of it on Desk took too long. {again}");
    assert_eq!(late("Desk", true), slow);
    let busy = format!("Desk is busy with pictures of other files. {again}");
    assert_eq!(late("Desk", false), busy);
}

/// Its asker closed the viewer or went on to the next file.
#[tokio::test]
async fn a_still_that_nobody_waits_for_any_more_is_not_made() {
    let mut d = desk(true).await;
    bed(&d);
    let others = MAKING.acquire().await.unwrap();
    d.ask_still("bed.png").await;
    drop(d.to);
    let end = timeout(Duration::from_secs(30), d.session).await;
    let end = end.expect("it waits on for its turn").unwrap();
    let why = end.unwrap_err().to_string();
    assert!(why.contains("hung up before its still"), "{why}");
    drop(others);
}
