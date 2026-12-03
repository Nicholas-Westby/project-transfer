//! The notes above the viewer's panes: what the transfer does to a file
//! only one computer has, and why copies that look alike are listed.

use crate::model::Direction;
use crate::viewer::text::{Body, Endings, Text};
use crate::viewer::{Alike, Copies, Pane, Shown};

pub(super) fn text_of(pane: &Result<Pane, String>) -> Option<&Text> {
    match pane {
        Ok(Pane {
            body: Body::Text(t),
            ..
        }) => Some(t),
        _ => None,
    }
}

/// What a single pane, or the same content, means for this transfer, or
/// that it leaves the file as it is.
pub(super) fn note(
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
/// say why the file is listed.
pub(super) fn alike_note(shown: &Shown, endings_said: bool) -> Option<&'static str> {
    let cut = [&shown.here, &shown.there]
        .iter()
        .any(|p| matches!(p, Some(Ok(p)) if p.cut));
    Some(match shown.alike? {
        _ if cut => {
            "The part shown reads the same in both copies. The difference is further on in \
             the file, or in something the viewer doesn't show."
        }
        Alike::Lines if endings_said => return None,
        Alike::Lines => {
            "The lines are the same in both copies. They differ only in line endings, a \
             byte-order mark or the line break at the end."
        }
        Alike::Bytes => {
            "Both copies have the same content. The transfer rewrites this file for another \
             reason, most likely whether it can be run as a program."
        }
    })
}
