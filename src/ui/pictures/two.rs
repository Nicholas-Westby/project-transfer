//! Two pictures of one file held against each other: side by side, one over
//! the other with a line between them to drag, or what differs. Whichever
//! its user chose last is how the next two show.

use super::actual::{self, Seen};
use super::laid::{Laid, halves, place};
use super::{MARGIN, difference, kept_of_two, own, slider, stops, words};
use crate::pictures::{Compared, Picture, Verdict};
use crate::ui::{arrows, marks, rows, scroll_pair, sheets, steady, widgets};
use egui::{Id, Rect, Ui, UiBuilder, Vec2, vec2};

/// The room between the pictures and what is over them.
const APART: f32 = 6.0;
/// What is over them, for the room it keeps.
const CHOICES: &str = "how two pictures are held against each other";
/// What is said of nearly any two pictures that differ.
const LIKELY: &str = "3.1% of the picture differs, in 3 places.";

/// How two pictures are held against each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    #[default]
    Beside,
    Slider,
    Difference,
}

/// The two copies of a file that are both pictures.
pub struct Two<'a> {
    pub pictures: [&'a Picture; 2],
    /// None if comparing them took too long.
    pub compared: Option<&'a Compared>,
    /// Their files are the same, byte for byte.
    pub same: bool,
    /// What a screen reader calls each.
    pub names: [&'a str; 2],
    /// Where each is: "here", "on Desk".
    pub whose: [&'a str; 2],
    /// The opening of the viewer they are in. Each starts anew.
    pub opened: u64,
}

/// The room each of two pictures has in `room`.
fn room_of_each(way: Way, room: Vec2) -> Vec2 {
    match way {
        Way::Beside => vec2(scroll_pair::half(room.x), room.y),
        Way::Slider | Way::Difference => room,
    }
}

/// How many of `all` places have a way from one to the next, where pictures
/// that are `own` large show in at most `room` points of height: none where
/// all of them are in sight.
fn in_part(ui: &Ui, own: Vec2, way: Way, room: f32, all: usize) -> usize {
    let each = room_of_each(way, vec2(ui.available_width(), room));
    if actual::counts(ui, own, each) {
        all
    } else {
        0
    }
}

/// Shows `two` in at most `room` points of height.
pub fn show(ui: &mut Ui, two: &Two<'_>, room: f32) {
    let bottom = ui.cursor().top() + room;
    let laid = Laid::of(two);
    let mut way = Way::default();
    steady::part(ui, CHOICES, (two.opened, false), |ui| {
        way = bar(ui, two, laid.own, room);
        ui.add_space(APART);
    });
    let there_is = laid.own * kept_of_two(ui, two.pictures).each;
    let (well, room) = place(ui, laid.own, there_is, bottom);
    if actual::counts(ui, laid.own, room_of_each(way, room)) {
        return at_own_size(ui, two, &laid.at(there_is), way, well);
    }
    if way == Way::Beside {
        for (i, well) in halves(well).into_iter().enumerate() {
            super::well(ui, well);
            // Both as large, so that what is in one is as high up in the
            // other.
            one_of(ui, two, &laid, i, super::placed(ui, laid.own, well));
        }
        return;
    }
    super::well(ui, well);
    let all = super::placed(ui, laid.own, well);
    match way {
        Way::Slider => slider::show(ui, two, &laid, (well, all), 50.0),
        _ => difference::show(ui, two, all),
    }
}

/// Draws the picture `i` of the two that are in `all` together.
fn one_of(ui: &Ui, two: &Two<'_>, laid: &Laid, i: usize, all: Rect) {
    super::shown(ui, two.pictures[i], two.names[i], laid.part(all, i));
}

/// `two` as large as they are, as far as they show in `well`: at first the
/// place that differs which its user went to, and the line is there too.
fn at_own_size(ui: &mut Ui, two: &Two<'_>, laid: &Laid, way: Way, well: Rect) {
    let first = laid.middle(two, stops::at(ui, two.opened));
    let line = first.map_or(well.width().min(laid.own.x) / 2.0, |at| at.x);
    let line = f64::from(100.0 * line / laid.own.x);
    let seen = Seen {
        opened: two.opened,
        own: laid.own,
        first: first.unwrap_or_default(),
        drags: way != Way::Slider,
    };
    match way {
        Way::Beside => actual::both(ui, &seen, two.names, well, |ui, i, all| {
            one_of(ui, two, laid, i, all);
        }),
        Way::Slider => actual::one(ui, &seen, "Both copies", well, |ui, all| {
            slider::show(ui, two, laid, (all.expand(MARGIN), all), line);
        }),
        Way::Difference => actual::one(ui, &seen, "What differs", well, |ui, all| {
            difference::show(ui, two, all);
        }),
    }
}

/// Shows `picture`, called `name`, while the other copy is still read: where
/// it will be beside or over that one, so that it doesn't move when that one
/// is there.
pub fn waiting(ui: &mut Ui, picture: &Picture, name: &str, room: f32, opened: u64) {
    let bottom = ui.cursor().top() + room;
    let own = own(picture);
    let way = ui.data(|d| d.get_temp(kept())).unwrap_or_default();
    steady::part(ui, CHOICES, (opened, true), |ui| {
        let line = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
        let words = WAYS.map(|(_, words)| words);
        let places = in_part(ui, own, Way::Beside, room, 3);
        let under = match beside(ui, &words, LIKELY, places) {
            true => 0.0,
            false => MARGIN + line,
        };
        ui.add_space(line + under + APART);
    });
    let (well, _) = place(ui, own, own * super::kept(ui, picture).each, bottom);
    let well = match way {
        Way::Beside => halves(well)[0],
        Way::Slider | Way::Difference => well,
    };
    super::in_viewer(ui, picture, name, well, opened);
}

/// Shows the one of two copies that is a picture, copy `i`, called `name`:
/// where it was while the other one was read. `other` draws what stands in
/// for that one.
pub fn one_of_two(
    ui: &mut Ui,
    (i, picture): (usize, &Picture),
    name: &str,
    (room, opened): (f32, u64),
    other: impl FnOnce(&mut Ui),
) {
    let bottom = ui.cursor().top() + room;
    steady::part(ui, CHOICES, (opened, false), |_| ());
    let own = own(picture);
    let (well, _) = place(ui, own, own * super::kept(ui, picture).each, bottom);
    let halves = halves(well);
    let mut beside = ui.new_child(UiBuilder::new().max_rect(halves[1 - i]));
    // In the order they are read.
    if i == 0 {
        super::in_viewer(ui, picture, name, halves[0], opened);
        other(&mut beside);
    } else {
        other(&mut beside);
        super::in_viewer(ui, picture, name, halves[1], opened);
    }
}

/// Where the last choice is kept for as long as the app runs.
fn kept() -> Id {
    Id::unique("how two pictures are held against each other")
}

const WAYS: [(Way, &str); 3] = [
    (Way::Beside, "Side by side"),
    (Way::Slider, "Slider"),
    (Way::Difference, "Difference"),
];

/// Whether what `differs` fits beside the choices called `words`, with what
/// goes from one of so many `places` to the next, if there are any. It needs
/// room for the legend too, whether that shows or not: what is said stays on
/// its line whichever way is chosen.
fn beside(ui: &Ui, words: &[&str], differs: &str, places: usize) -> bool {
    let text = |words: &str| widgets::text_width(ui, words) + ui.spacing().item_spacing.x;
    let pad = 2.0 * ui.spacing().button_padding.x;
    let buttons: f32 = words.iter().map(|words| text(words) + pad).sum();
    let stops = match places {
        0 | 1 => 0.0,
        all => MARGIN + stops::wide(ui, all),
    };
    let after = 2.0 * MARGIN + text(differs) + stops + difference::LEGEND;
    buttons + after <= ui.available_width()
}

/// The choice of how they are held against each other, and what differs.
/// They are `own` large, over which there are `room` points of height.
fn bar(ui: &mut Ui, two: &Two<'_>, own: Vec2, room: f32) -> Way {
    let mut chosen: Way = ui.data(|d| d.get_temp(kept())).unwrap_or_default();
    // There is none to show if finding it took too long.
    let has = |way: Way| way != Way::Difference || two.compared.is_some();
    if !has(chosen) {
        chosen = Way::Beside;
    }
    let differs = words::differs(two.pictures, two.compared, two.same);
    let lie = |found| words::lie(two.pictures, found);
    let differs = match two.compared.and_then(lie) {
        Some(lie) => format!("{differs} {lie}"),
        None => differs,
    };
    let choices = WAYS.into_iter().filter(|(way, _)| has(*way));
    let words: Vec<&str> = choices.clone().map(|(_, words)| words).collect();
    let all = two.compared.map_or(0, |found| found.places.len());
    // Side by side each has the least room.
    let most = in_part(ui, own, Way::Beside, room, all);
    let beside = beside(ui, &words, &differs, most);
    let places = in_part(ui, own, chosen, room, all);
    arrows::row(ui, |ui| {
        for (way, words) in choices {
            let button = marks::choice(ui, chosen == way, words);
            if chosen == way {
                // The keyboard's ring on another one looks as if that one
                // were chosen.
                sheets::starts_at(ui.ctx(), button.id);
            }
            if button.clicked() {
                chosen = way;
                ui.data_mut(|d| d.insert_temp(kept(), way));
            }
        }
        if beside {
            ui.add_space(MARGIN);
            found(ui, two, (&differs, places), chosen);
        }
    });
    if !beside {
        // Clear of what lights a choice up.
        ui.add_space(MARGIN);
        ui.horizontal_wrapped(|ui| found(ui, two, (&differs, places), chosen));
    }
    chosen
}

/// What `differs` between `two`, what goes from one of so many `places` to
/// the next, and what the colours mean where any show.
fn found(ui: &mut Ui, two: &Two<'_>, (differs, places): (&str, usize), chosen: Way) {
    widgets::muted(ui, differs);
    if places > 1 {
        ui.add_space(MARGIN);
        stops::show(ui, two.opened, places);
    }
    let lit = |found: &Compared| found.verdict == Verdict::Differ;
    if chosen == Way::Difference && two.compared.is_some_and(lit) {
        ui.add_space(MARGIN);
        // It means nothing in pieces.
        rows::room_for(ui, difference::LEGEND);
        difference::legend(ui);
    }
}
