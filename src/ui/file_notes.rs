//! The notes above the viewer's panes: what the transfer does to a file
//! only one computer has, who changed one since the last transfer, and why
//! copies that look alike are listed.

use super::widgets::this_computer;
use crate::model::Direction;
use crate::transfer::check::Side;
use crate::viewer::text::{Body, Endings, Text};
use crate::viewer::{Alike, Copies, FileAsk, Opener, Pane, Shown};

pub(super) fn text_of(pane: &Result<Pane, String>) -> Option<&Text> {
    match pane {
        Ok(Pane {
            body: Body::Text(t),
            ..
        }) => Some(t),
        _ => None,
    }
}

/// What there is to say of a file before its copies, whose line in its list
/// is `unticked` or not.
pub(super) fn note(file: &FileAsk, peer: &str, unticked: bool) -> Option<String> {
    match file.opener {
        Opener::Preview(way) => preview_note(file.copies, way, peer, unticked),
        Opener::Page(by) => Some(page_note(file.copies, by, peer, unticked)),
    }
}

/// Who changed the file since the last transfer, and what the button of its
/// card does with one that only one computer has.
fn page_note(copies: Copies, by: Option<Side>, peer: &str, unticked: bool) -> String {
    let (who, other, verb) = match by {
        Some(Side::Here) => (this_computer(), peer, "push"),
        Some(Side::There) => (peer, this_computer(), "pull"),
        None => {
            return "Changed on both computers since the last transfer. One copy can replace \
                    the other."
                .into();
        }
    };
    let (what, goes) = match (copies, by) {
        (Copies::Both | Copies::SameContent, _) => ("Changed", String::new()),
        (Copies::Here, Some(Side::Here)) | (Copies::There, Some(Side::There)) => {
            ("New", format!(" The {verb} copies it to {other}."))
        }
        _ => ("Removed", format!(" The {verb} removes it on {other} too.")),
    };
    let goes = match unticked {
        true => format!(" It is unticked, so the {verb} leaves it out."),
        false => goes,
    };
    format!("{what} on {who} since the last transfer.{goes}")
}

/// What a single pane, or the same content, means for this transfer, or
/// that it leaves the file as it is.
fn preview_note(
    copies: Copies,
    direction: Direction,
    peer: &str,
    unticked: bool,
) -> Option<String> {
    if unticked {
        return Some(left_note(copies, direction, peer));
    }
    Some(match (copies, direction) {
        (Copies::Both, _) => return None,
        (Copies::SameContent, _) => {
            format!("Only the modified time differs. The content is the same here and on {peer}.")
        }
        (Copies::Here, Direction::Push) => {
            format!("Only this computer has this file. The push copies it to {peer}.")
        }
        (Copies::Here, Direction::Pull) => {
            "Only this computer has this file. The pull removes it here.".to_string()
        }
        (Copies::There, Direction::Push) => {
            format!("Only {peer} has this file. The push removes it there.")
        }
        (Copies::There, Direction::Pull) => {
            format!("Only {peer} has this file. The pull copies it here.")
        }
    })
}

/// What an unticked file's transfer does: nothing.
fn left_note(copies: Copies, direction: Direction, peer: &str) -> String {
    let (verb, there) = match direction {
        Direction::Push => ("push", format!("on {peer}")),
        Direction::Pull => ("pull", "here".to_string()),
    };
    let only = match copies {
        Copies::Here => "Only this computer has this file. ".to_string(),
        Copies::There => format!("Only {peer} has this file. "),
        Copies::Both | Copies::SameContent => String::new(),
    };
    let sent_only = matches!(
        (copies, direction),
        (Copies::Here, Direction::Push) | (Copies::There, Direction::Pull)
    );
    if sent_only {
        format!("{only}It is unticked, so the {verb} doesn't copy it.")
    } else {
        format!("{only}It is unticked, so the {verb} leaves the copy {there} as it is.")
    }
}

/// Said when the copies end their lines differently, which lining them up
/// leaves out.
pub(super) fn endings_note(shown: &Shown, peer: &str) -> Option<String> {
    let (Some(here), Some(there)) = (&shown.here, &shown.there) else {
        return None;
    };
    let (a, b) = (text_of(here)?.endings, text_of(there)?.endings);
    if a == b || a == Endings::None || b == Endings::None {
        return None;
    }
    Some(format!(
        "Line endings differ: {} here, {} on {peer}. Lines are lined up without them.",
        a.name(),
        b.name()
    ))
}

/// Said when every line matches, so two panes that look the same still
/// say why the file is listed where it was opened. `endings_said` is whether
/// `endings_note` is over it.
pub(super) fn alike_note(shown: &Shown, opener: Opener, endings_said: bool) -> Option<String> {
    let unseen = match shown.alike? {
        // A cut hides the final line break but never the initial mark or
        // the line endings already read, even in two mixed files.
        Alike::Lines(u) if shown.cut() && (u.mark || (u.endings && !endings_said)) => {
            let what = match (u.mark, u.endings && !endings_said) {
                (true, true) => "line endings and a byte-order mark at the start",
                (true, false) => "a byte-order mark at the start",
                _ => "line endings",
            };
            return Some(format!("The part shown differs in {what}."));
        }
        _ if shown.cut() && endings_said => {
            return Some("Nothing else differs in the part shown.".into());
        }
        _ if shown.cut() => {
            return Some(
                "The part shown reads the same in both copies. The difference is further on in \
                 the file, or in something the viewer doesn't show."
                    .into(),
            );
        }
        Alike::Bytes => {
            let why = match opener {
                Opener::Preview(_) => {
                    "The transfer rewrites this file for another reason, most likely whether it \
                     can be run as a program."
                }
                Opener::Page(_) => {
                    "Either one was changed again since the last check, or they differ in \
                     whether the file can be run as a program."
                }
            };
            return Some(format!("Both copies have the same content. {why}"));
        }
        Alike::Lines(unseen) => unseen,
    };
    let each = [
        (unseen.endings && !endings_said, "line endings"),
        (unseen.mark, "a byte-order mark at the start"),
        (unseen.last, "the line break at the end"),
    ];
    let more = each.into_iter().filter(|(differs, _)| *differs);
    let more: Vec<&str> = more.map(|(_, what)| what).collect();
    let more = more.join(" and ");
    Some(match (endings_said, more.is_empty()) {
        (true, true) => "Nothing else differs.".into(),
        (true, false) => format!("Otherwise they differ only in {more}."),
        (false, _) => {
            format!("The lines are the same in both copies. They differ only in {more}.")
        }
    })
}
