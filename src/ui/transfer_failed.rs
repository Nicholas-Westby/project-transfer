//! What went wrong in a transfer, and on which computer: the sheet for one
//! that stopped, and the files one could not write.

use super::theme::Palette;
use super::widgets::{self, plural};
use super::{dialogs, transfer_sheet::done_row};
use crate::core::{Stopped, happened};
use crate::net::Place;
use crate::transfer::Failure;
use egui::{Label, RichText, Ui};

/// The sheet's body for a transfer, or the comparison before it, that
/// stopped: what went wrong, where, and what to do. True once closed.
pub(super) fn body(ui: &mut Ui, s: &Stopped, peer: &str) -> bool {
    let pal = Palette::of(ui.ctx());
    let title = match (s.writing, s.unapproved) {
        (true, _) => "The transfer stopped",
        (false, Some(_)) => "The request wasn't approved",
        (false, None) => "Could not compare the folders",
    };
    dialogs::sheet_title(ui, title);
    dialogs::sheet_body(ui, |ui| match s.place {
        // Nothing went wrong, so there is nothing to fix.
        None => {
            ui.add(Label::new(RichText::new(s.said(peer)).color(pal.ink)).wrap());
            if s.unapproved.is_some() {
                widgets::small_muted(ui, copied(s));
            }
        }
        Some(place) => {
            ui.add(Label::new(RichText::new(&s.why).color(pal.removed)).wrap());
            ui.add_space(4.0);
            ui.label(RichText::new(happened(place, peer)).color(pal.ink));
            widgets::small_muted(ui, advice(s, place, peer));
        }
    });
    done_row(ui)
}

fn copied(s: &Stopped) -> &'static str {
    match s.writing {
        true => "Files already copied stay in place.",
        false => "Nothing was copied.",
    }
}

fn advice(s: &Stopped, place: Place, peer: &str) -> String {
    let copied = copied(s);
    // Most errors say what to do already.
    if s.why.to_lowercase().contains("try again") {
        return copied.into();
    }
    let next = match place {
        Place::Here => "Fix it on this computer, then try again.".to_string(),
        Place::Peer => format!("Fix it on {peer}, then try again."),
        Place::Connection => format!("Try again when {peer} is reachable."),
    };
    format!("{copied} {next}")
}

/// Failures by the computer they happened on, this one first, each group
/// under its header: "2 files could not be written on Desk:".
pub(super) fn by_computer<'a>(
    failures: &'a [Failure],
    peer: &str,
) -> Vec<(String, Vec<&'a Failure>)> {
    let there = |f: &&Failure| f.place == Place::Peer;
    let (theirs, mine): (Vec<&Failure>, Vec<&Failure>) = failures.iter().partition(there);
    [(mine, "this computer"), (theirs, peer)]
        .into_iter()
        .filter(|(list, _)| !list.is_empty())
        .map(|(list, on)| {
            let n = plural(list.len() as u64, "file", "files");
            (format!("{n} could not be written on {on}:"), list)
        })
        .collect()
}
