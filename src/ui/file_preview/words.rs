//! What is said of a file beside its name: what it is, how large, and why
//! nothing of it shows.

use super::{Card, Known};
use crate::run_files::{Excerpt, Look};
use crate::units::{self, size};
use crate::viewer::media::{Unshown, Why};

/// "1280 × 800 PNG · 25.6 KB · in shots".
pub fn facts(card: &Card) -> String {
    let (what, read) = match &card.known {
        Known::Here(p) => (Some(is(&p.look)), Some(p.size)),
        Known::Soon | Known::Nothing => (None, None),
    };
    // It may have changed since it was chosen. One that couldn't be read
    // didn't say how large it is.
    let long = read.filter(|n| *n > 0).or(card.size).map(size);
    let all = [what, long, card.place.map(String::from)];
    all.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

fn is(look: &Look) -> String {
    match look {
        Look::Text(e) if e.text.is_empty() => "Empty".into(),
        Look::Text(e) => match e.lines {
            Some(1) => "Text, 1 line".into(),
            Some(n) => format!("Text, {} lines", units::count(n)),
            None => "Text".into(),
        },
        Look::Picture(p) => p.facts(),
        Look::Nothing(what) => unshown(what),
        Look::Online => "Kept online, so not shown".into(),
        Look::Failed(why) => format!("Can't be shown: {}", why.trim_end_matches('.')),
    }
}

/// "ZIP archive, can't be shown here", "PNG, damaged or incomplete".
fn unshown(what: &Unshown) -> String {
    let Some(kind) = what.kind else {
        return "Can't be shown here".into();
    };
    let mut letters = kind.name.chars();
    let first = letters.next().map(char::to_uppercase);
    let name: String = first.into_iter().flatten().chain(letters).collect();
    match what.why {
        Why::Damaged => format!("{name}, damaged or incomplete"),
        Why::TooLarge => format!("{name}, too large to show"),
        Why::NoPicture | Why::NoStill | Why::Older => format!("{name}, can't be shown here"),
        // Its button is still there.
        Why::Unasked | Why::Late => name,
    }
}

/// What the button says that shows the rest of a long text, of which so far
/// only the `first` shows.
pub fn rest(e: &Excerpt, first: &str) -> String {
    let lines = |text: &str| text.split('\n').count();
    let all = lines(&e.text);
    // Of long lines it may not be the lines that are more.
    match (e.cut, all > lines(first)) {
        (false, true) => format!("Show all {} lines", units::count(all)),
        (false, false) => "Show the whole text".into(),
        (true, true) => format!("Show the first {} lines", units::count(all)),
        (true, false) => format!("Show the first {}", size(e.text.len() as u64)),
    }
}

/// How much of a text shows, if not all of it.
pub fn cut(e: &Excerpt) -> Option<String> {
    if !e.cut {
        return None;
    }
    let shown = e.text.split('\n').count();
    Some(match e.lines {
        Some(all) if all > shown => format!(
            "Only the first {} of {} lines show here.",
            units::count(shown),
            units::count(all)
        ),
        // As one does that ends within its last line.
        _ => format!("Only its first {} show here.", size(e.text.len() as u64)),
    })
}
