//! What a file holds, under its card: a picture as large as the sheet has
//! room for, or a text. Of a long one only the start shows until its user
//! asks for the rest, as what comes after it in the sheet would be a long
//! way down.

use super::super::proposal::text;
use super::super::theme::Palette;
use super::super::{focus, links, pictures, said, widgets};
use super::{Card, Shows, words};
use crate::proposals::fold::Reader;
use crate::run_files::{Excerpt, Look};
use egui::Ui;

/// How many lines and bytes of a long text show at first.
const FIRST: (usize, usize) = (200, 16_000);
/// One with no more than this shows whole: the button that shows the rest
/// would gain little.
const ENOUGH: (usize, usize) = (250, 20_000);

/// Draws what the file of `card` holds, a long text `whole` or its start.
/// Whether its user asks for the other.
pub(super) fn show(ui: &mut Ui, card: &Card, shows: Shows, whole: bool) -> bool {
    let look = match shows {
        Shows::Look(look) => look,
        Shows::Soon => {
            widgets::small_muted(ui, "Reading the file…");
            return false;
        }
        Shows::Nothing => return false,
    };
    match look {
        Look::Text(e) => long(ui, card, e, whole),
        Look::Picture(picture) => {
            // Its name and the button that hides it stay in sight with it.
            let room = (ui.ctx().content_rect().height() * 0.6).max(160.0);
            pictures::one(ui, picture, card.name, room);
            false
        }
        Look::Nothing(_) | Look::Online | Look::Failed(_) => false,
    }
}

fn long(ui: &mut Ui, card: &Card, e: &Excerpt, whole: bool) -> bool {
    let first = first_of(&e.text);
    let part = first.filter(|_| !whole);
    let shown = part.unwrap_or(&e.text);
    text::script(ui, &text::folded(ui, shown, reader(card.name, e)));
    if part.is_none()
        && let Some(note) = words::cut(e)
    {
        ui.add_space(2.0);
        widgets::small_muted(ui, note);
    }
    let Some(first) = first else {
        return false;
    };
    let label = match whole {
        true => "Show less".into(),
        false => words::rest(e, first),
    };
    let route = Palette::of(ui.ctx()).route;
    // One button for both, so the keyboard stays on it.
    let r = focus::keep(ui, "the rest", |ui| links::quiet(ui, &label, Some(route)));
    let r = said::named(r, &format!("{label} of {} for {}", card.which(), card.of));
    // With less over it, it is further up, where it was before all showed.
    let id = r.id.with("comes into view");
    if ui.data_mut(|d| d.remove_temp::<bool>(id)).is_some() {
        ui.scroll_to_rect(r.rect, None);
    }
    if whole && r.clicked() {
        ui.data_mut(|d| d.insert_temp(id, true));
    }
    r.clicked()
}

/// The start of `text`, where that is long enough to begin with less of it.
fn first_of(text: &str) -> Option<&str> {
    let (lines, bytes) = ENOUGH;
    if text.len() <= bytes && text.split('\n').count() <= lines {
        return None;
    }
    let (lines, bytes) = FIRST;
    let ends = text.match_indices('\n').nth(lines - 1);
    let end = ends.map_or(text.len(), |(at, _)| at).min(bytes);
    Some(&text[..text.floor_char_boundary(end)])
}

/// Who reads the file: in a script, a character that only looks like
/// another does something else than it seems to.
fn reader(name: &str, e: &Excerpt) -> Reader {
    const SCRIPTS: [&str; 18] = [
        "sh", "bash", "zsh", "fish", "ps1", "psm1", "bat", "cmd", "vbs", "py", "rb", "pl", "php",
        "lua", "js", "mjs", "cjs", "ts",
    ];
    let ending = name.rsplit_once('.').map(|(_, end)| end.to_lowercase());
    let runs = ending.is_some_and(|end| SCRIPTS.contains(&end.as_str()));
    match runs || e.text.starts_with("#!") {
        true => Reader::Shell,
        false => Reader::Person,
    }
}

#[cfg(test)]
#[path = "in_place_tests.rs"]
mod tests;
