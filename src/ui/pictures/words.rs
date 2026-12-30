//! What is said of pictures: what a file is and why nothing of it shows,
//! how much two differ, and how two of different sizes are held against
//! each other.

use crate::pictures::{Compared, Fit, More, Picture, Sort, Verdict};
use crate::units::size;
use crate::viewer::media::{Unshown, Why};

/// What a picture is, for a screen reader: "a PNG picture, 1920 by 1080",
/// "the first frame of a GIF picture, 64 by 64, cut short".
pub fn is(picture: &Picture) -> String {
    let part = match (picture.kind.sort, picture.more) {
        (Sort::Video, _) => "a still from ",
        (Sort::Document, _) => "the first page of ",
        (_, Some(More::Moves)) => "the first frame of ",
        (_, Some(More::Several)) => "the first picture in ",
        (_, Some(More::Sizes) | None) => "",
    };
    let sides = picture.size.map(|[w, h]| format!(", {w} by {h}"));
    let sides = sides.unwrap_or_default();
    let short = if picture.cut_short { ", cut short" } else { "" };
    format!("{part}{}{sides}{short}", picture.kind.is)
}

/// What is said over a picture that is a moment of something that moves.
pub fn moment(picture: &Picture) -> Option<&'static str> {
    match (picture.kind.sort, picture.more) {
        (Sort::Video, _) => Some("Still from the video"),
        (_, Some(More::Moves)) => Some("First frame"),
        _ => None,
    }
}

/// Why nothing shows of a file of `bytes` bytes, which is on the computer
/// `there` or, without one, on this one.
pub fn unshown(what: &Unshown, bytes: u64, there: Option<&str>) -> String {
    let long = size(bytes);
    let Some(kind) = what.kind else {
        return format!(
            "This file is neither text nor a picture, so there is nothing to show. It is {long}."
        );
    };
    let is = kind.is;
    match what.why {
        Why::NoPicture => format!("This is {is} of {long}. What is in it can't be shown here."),
        Why::Damaged => {
            format!(
                "This is {is} of {long}, but it is damaged or incomplete, so it can't be shown."
            )
        }
        Why::TooLarge => format!("This is {is} of {long}, which is too large to show here."),
        Why::NoStill | Why::Unasked | Why::Late => {
            let part = match kind.sort {
                Sort::Video => "still",
                _ => "preview",
            };
            let none = match (there, what.why) {
                // One that sends none may well show one to its own user.
                (Some(there), _) => format!("{there} sent no {part} of it."),
                (None, Why::Late) => format!(
                    "Making a {part} of it took too long. Close this and open it again in a moment."
                ),
                (None, _) => format!("This computer can't make a {part} of it."),
            };
            format!("This is {is} of {long}. {none}")
        }
        Why::Older => {
            let whose = there.unwrap_or("this computer");
            format!("This is {is} of {long}. Update Project Transfer on {whose} to see it here.")
        }
    }
}

/// How much two pictures differ, and in how many places. `compared` is None
/// if that took too long to find out. Nothing does if their files are the
/// `same`, whatever they have besides the pictures that show, but two
/// computers can make other pictures of one and the same file.
pub fn differs(pictures: [&Picture; 2], compared: Option<&Compared>, same: bool) -> String {
    if same {
        let shows = compared.is_some_and(|found| found.verdict == Verdict::Differ);
        return match shows {
            true => "Nothing differs but how each computer shows it.".into(),
            false => "Nothing differs.".into(),
        };
    }
    let Some(found) = compared else {
        return "Comparing the two took too long, so what differs isn't marked.".into();
    };
    let stills = pictures.iter().any(|p| !p.whole());
    match found.verdict {
        Verdict::Same if stills => "What shows of the two is the same.".into(),
        Verdict::Same => "The same picture, pixel for pixel. Only its file differs.".into(),
        Verdict::Alike => "The two look the same. What differs is too slight to see.".into(),
        Verdict::Differ => {
            let how = match found.places.len() {
                0 => ", but only faintly".to_string(),
                1 => ", in one place".to_string(),
                n => format!(", in {n} places"),
            };
            format!("{} of the picture differs{how}.", share(found.share))
        }
    }
}

/// A share of a whole that is more than none of it.
fn share(part: f32) -> String {
    let percent = f64::from(part) * 100.0;
    match percent {
        p if p < 0.1 => "Less than 0.1%".into(),
        p if p < 9.95 => format!("{p:.1}%"),
        p if p < 99.5 => format!("{p:.0}%"),
        p if p < 100.0 => "Nearly all".into(),
        _ => "All".into(),
    }
}

/// How two pictures of different sizes lie over each other. How large each
/// is stands over it, unless nobody knows: a still is as large as whoever
/// made it likes, and says nothing of its file's picture.
pub fn lie(pictures: [&Picture; 2], compared: &Compared) -> Option<&'static str> {
    let known = pictures.iter().all(|p| p.size.is_some());
    match compared.fit {
        Fit::Scaled if known => Some("They are compared at the smaller size."),
        Fit::Same | Fit::Scaled => None,
        Fit::Corner => Some("Both start at the top left."),
    }
}

/// Said of pictures that are to show at their own size, where there is only
/// a smaller copy of them to draw, `kept` of it: that of the `one` that
/// shows, or of two. The one is on the computer `there` or, without one, on
/// this one.
pub fn smaller(
    one: Option<&Picture>,
    compared: Option<&Compared>,
    kept: f32,
    there: Option<&str>,
) -> Option<String> {
    if kept > 0.995 {
        return None;
    }
    let part = (kept * 100.0).floor().max(1.0);
    let scaled = compared.is_some_and(|c| c.fit == Fit::Scaled);
    Some(match one {
        Some(still) if still.is_still() => {
            let made = match there {
                Some(there) => format!("{there} sent a"),
                None => "this computer could only make a".into(),
            };
            format!("The picture is shown at {part}% of its size, as {made} smaller copy.")
        }
        Some(_) => {
            format!("The picture is shown at {part}% of its size, as it is too large for more.")
        }
        None if scaled => {
            format!("The larger one is shown at {part}% of its size, as it is too large for more.")
        }
        None => {
            format!("Both are shown at {part}% of their size, as they are too large for more.")
        }
    })
}

/// Said of the copy here, the other one or both, where a file ends before
/// its picture does. `there` is such as "on Desk".
pub fn cut_short(copies: [Option<&Picture>; 2], there: &str) -> Option<String> {
    let place = match copies.map(|copy| copy.is_some_and(|p| p.cut_short)) {
        [false, false] => return None,
        [true, false] => "here",
        [false, true] => there,
        [true, true] => {
            let both = "Both files end before their pictures do, so part of each may be missing.";
            return Some(both.into());
        }
    };
    Some(format!(
        "The file {place} ends before its picture does, so part of the picture may be missing."
    ))
}

/// Said when not all that is in two files is compared, but one picture of
/// several, or what a system made of them.
pub fn stills(pictures: [&Picture; 2]) -> Option<String> {
    let more = pictures.iter().find_map(|p| p.more);
    let copies = pictures.iter().any(|p| p.is_still());
    if more.is_none() && !copies {
        return None;
    }
    let any = |sort| pictures.iter().any(|p| p.kind.sort == sort);
    if any(Sort::Video) {
        return Some(
            "Only a still from each video is compared. Each computer picks its own, so they can \
             differ although the videos don't."
                .into(),
        );
    }
    if any(Sort::Document) {
        return Some("Only the first page of each is compared.".into());
    }
    let one = more.map(|more| match more {
        More::Moves => "the first frame",
        More::Several => "the first picture",
        More::Sizes => "one size",
    });
    let slight = "so a slight difference may not show";
    Some(match (one, copies) {
        (Some(one), false) => format!("Only {one} of each is compared."),
        (Some(one), true) => {
            format!(
                "Only {one} of each is compared, as a smaller copy that its computer made, {slight}."
            )
        }
        (None, _) => {
            format!("A smaller copy of each is compared, which its computer made, {slight}.")
        }
    })
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
