//! The links in a note, listed under its text, which is a field to type
//! in. Another computer may have written them, so each says where it goes
//! before it is followed: its host is whole whatever has to be cut, what
//! could pass for something else is marked as in a proposal (`fold`), and
//! the rest shows on hover. Nothing opens without a click. The cut is in
//! the middle of the rest, as what tells two links apart is mostly at
//! their end.

use super::super::proposal::text::marker;
use super::super::theme::Palette;
use super::super::tips::Tips as _;
use super::super::{links, menu, widgets};
use crate::proposals::fold::{Bit, Reader, fold};
use crate::scratchpad::links::Link;
use crate::units::count;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Button, Event, Galley, OpenUrl, Response, RichText, Role, Stroke};
use egui::{TextStyle, Ui, WidgetInfo};
use std::sync::Arc;

/// The most links the list of all of them holds.
const MOST: usize = 100;
/// How much of an address is told on hover and to a screen reader. More
/// would cover the window, and no one reads it.
const TOLD: usize = 1000;

/// Room between the boxes that two links under each other light up in.
const APART: f32 = 2.;

/// A link as it is drawn.
struct Laid {
    text: Arc<Galley>,
    /// All of it in words, with its markers.
    told: String,
    cut: bool,
}

/// What of an address shows whole or not at all.
#[derive(Clone, Copy)]
enum Piece<'a> {
    Letter(char),
    Marker(&'a str),
}

/// The links under a note's text: a few lines of them, and a list of all
/// where that isn't enough. None is followed before the note `settled`.
pub(super) fn show(ui: &mut Ui, found: &[Link], settled: bool) {
    // A short window needs its room for the text.
    let most = match ui.ctx().content_rect().height() < 640. {
        true => 1,
        false => 3,
    };
    let wide = ui.available_width();
    let laid = found.iter().take(most).map(|link| lay(ui, link, wide));
    let laid: Vec<Laid> = laid.collect();
    let lines = |n: usize| -> usize { laid[..n].iter().map(|l| l.text.rows.len()).sum() };
    let all = found.len() <= most && lines(laid.len()) <= most;
    let shown = match all {
        true => laid.len(),
        // The button for the list takes a line too.
        false => (0..laid.len())
            .rev()
            .find(|n| lines(*n) < most)
            .unwrap_or(0),
    };
    // Each is tall enough to hit on its own, and the text gets the rest.
    let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, APART);
    for (link, laid) in found.iter().zip(laid).take(shown) {
        let told = laid.told.clone();
        let button = links::frameless(ui, Button::new(laid.text.clone()));
        let r = explained(button, &laid);
        r.widget_info(|| WidgetInfo::labeled(Role::Link, true, &told));
        follow(ui, link, &r, settled);
    }
    ui.spacing_mut().item_spacing.y = gap;
    if shown > 0 {
        ui.add_space(gap - APART);
    }
    if !all {
        list(ui, found, settled);
    }
}

/// What the button for the list of `found` says.
pub(super) fn label(found: &[Link]) -> String {
    format!("All links ({})", count(found.len()))
}

/// The button for the list of all links, and that list: as wide as the
/// longest of them, where the window has the room.
pub(super) fn list(ui: &mut Ui, found: &[Link], settled: bool) {
    let label = label(found);
    let list = widgets::dropdown(ui, RichText::new(&label), true);
    let room = menu::room(ui, &list);
    menu::under(&list, &label).show(|ui| {
        let pad = 2. * ui.spacing().button_padding.x;
        let whole = |link| lay(ui, link, f32::INFINITY).text.size().x;
        let widest = found.iter().take(MOST).map(whole).fold(0., f32::max);
        let bar = ui.spacing().scroll.allocated_width();
        ui.set_width((widest.ceil() + pad + bar).min(room.x));
        menu::list(ui, room.y, |ui| {
            let wide = ui.available_width() - pad;
            for link in found.iter().take(MOST) {
                let laid = lay(ui, link, wide);
                let told = laid.told.clone();
                let r = explained(ui.add(Button::new(laid.text.clone())), &laid);
                r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &told));
                if follow(ui, link, &r, settled) {
                    ui.close();
                }
            }
            if found.len() > MOST {
                let first = format!("Only the first {MOST} are listed.");
                widgets::small_muted(ui, first);
            }
        });
    });
}

/// `r` with what a click does, or for an address that is cut, all of it.
fn explained(r: Response, laid: &Laid) -> Response {
    r.tip(match laid.cut {
        true => laid.told.as_str(),
        false => "Opens in your browser",
    })
}

/// Opens `link` in the browser once `r` is clicked. The second half of a
/// double click would open it twice, and a key held down again and again.
fn follow(ui: &Ui, link: &Link, r: &Response, settled: bool) -> bool {
    let held = |e: &Event| matches!(e, Event::Key { repeat: true, .. });
    let held = ui.input(|i| i.events.iter().any(held));
    let go = settled && r.clicked() && !r.double_clicked() && !r.triple_clicked() && !held;
    if go {
        ui.ctx().open_url(OpenUrl::new_tab(&link.address));
    }
    go
}

/// `link` in as many lines of `wide` points as its host takes, with the
/// middle of the rest cut if it doesn't fit.
fn lay(ui: &Ui, link: &Link, wide: f32) -> Laid {
    let (host, rest) = link.address.split_at(link.host);
    let (host, rest) = (bits(host), bits(rest));
    let words = host.iter().chain(&rest).map(|b| match b {
        Bit::Text(t) | Bit::Marker(t) => t.as_str(),
    });
    let words: String = words.collect();
    let (host, rest) = (pieces(&host), pieces(&rest));
    let laid = |parts: &[&[Piece<'_>]]| {
        let job = job(ui, parts, wide);
        ui.ctx().fonts_mut(|f| f.layout_job(job))
    };
    let gap = [Piece::Letter('…')];
    // The cut takes room for its "…", and none of the host.
    let lines = laid(&[&host, &gap]).rows.len();
    let mut text = laid(&[&host, &rest]);
    let cut = text.rows.len() > lines;
    if cut {
        // Two thirds of what is left are of the end.
        let with = |keep: usize| {
            let start = keep / 3;
            let end = rest.len() - (keep - start);
            laid(&[&host, &rest[..start], &gap, &rest[end..]])
        };
        let (mut fits, mut most) = (0, rest.len().min(TOLD) - 1);
        while fits < most {
            let keep = (fits + most).div_ceil(2);
            match with(keep).rows.len() <= lines {
                true => fits = keep,
                false => most = keep - 1,
            }
        }
        text = with(fits);
    }
    let told = match words.char_indices().nth(TOLD) {
        Some((at, _)) => {
            let more = words[at..].chars().count();
            format!("{}… and {} more characters", &words[..at], count(more))
        }
        None => words,
    };
    Laid { text, told, cut }
}

/// `text`, a part of an address, with a marker for all that could pass
/// for something else: a program reads it, as a shell does a command.
fn bits(text: &str) -> Vec<Bit> {
    fold(text, Reader::Shell)
        .into_iter()
        .flat_map(|line| line.bits)
        .collect()
}

fn pieces(bits: &[Bit]) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    for bit in bits {
        match bit {
            Bit::Text(t) => out.extend(t.chars().map(Piece::Letter)),
            Bit::Marker(t) => out.push(Piece::Marker(t)),
        }
    }
    out
}

/// `parts` one after the other.
fn job(ui: &Ui, parts: &[&[Piece<'_>]], wide: f32) -> LayoutJob {
    let route = Palette::of(ui.ctx()).route;
    let font = TextStyle::Button.resolve(ui.style());
    let plain = TextFormat {
        underline: Stroke::new(1., route),
        ..TextFormat::simple(font, route)
    };
    let mut job = LayoutJob {
        wrap: TextWrapping {
            max_width: wide,
            break_anywhere: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut text = String::new();
    for piece in parts.iter().copied().flatten() {
        match piece {
            Piece::Letter(c) => text.push(*c),
            Piece::Marker(t) => {
                job.append(&std::mem::take(&mut text), 0., plain.clone());
                job.append(t, 0., marker(ui));
            }
        }
    }
    job.append(&text, 0., plain);
    job
}
