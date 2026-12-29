//! What the button of a card on a project's page (`file_cards`) says, and
//! the small print under it.

use super::widgets::{plural, this_computer};
use crate::model::Direction;

/// What a card moves, as its lines are ticked.
pub(super) struct Moves<'a> {
    pub(super) dir: Direction,
    pub(super) peer: &'a str,
    /// Files it writes, and files it takes away.
    pub(super) files: [u64; 2],
    pub(super) description: bool,
    /// All of it is in sight, so no preview comes first.
    pub(super) sure: bool,
    /// Lines of the card were unticked.
    pub(super) some: bool,
    /// Something differs that isn't on this card.
    pub(super) apart: bool,
    /// The card has no room for all of its files.
    pub(super) cut: bool,
}

impl Moves<'_> {
    pub(super) fn label(&self) -> String {
        let (peer, [kept, gone]) = (self.peer, self.files);
        let (verb, to, on_it) = match self.dir {
            Direction::Push => ("Push", format!("to {peer}"), format!("on {peer}")),
            Direction::Pull => (
                "Pull",
                format!("from {peer}"),
                format!("on {}", this_computer()),
            ),
        };
        let changes = |n: u64| plural(n, "change", "changes");
        let alone = self.description && self.files == [0, 0];
        let written = kept + u64::from(self.description);
        match (self.sure, written, gone) {
            (_, 0, 0) => "Nothing ticked".into(),
            (true, ..) if alone => format!("{verb} description {to}"),
            (false, ..) if alone => "Review the description…".into(),
            (false, ..) => format!("Review {}…", changes(written + gone)),
            (true, n, 0) => format!("{verb} {} {to}", changes(n)),
            (true, 0, n) => format!("Delete {} {on_it}", plural(n, "file", "files")),
            (true, n, r) => format!(
                "{verb} {}, delete {} {on_it}",
                changes(n),
                plural(r, "file", "files")
            ),
        }
    }

    /// Whether only what is ticked goes, and nothing else of the project.
    pub(super) fn chosen(&self) -> bool {
        self.some || self.apart
    }

    pub(super) fn note(&self) -> &'static str {
        match (self.some, self.apart) {
            _ if self.cut => "More files changed than fit here. The review has them all.",
            (true, _) => "Only the ticked lines go. Everything else stays as it is.",
            (false, true) => {
                "Only what is listed here goes. The rest stays as it is, and so do the commands."
            }
            (false, false) => "Commands are brought in line on both computers.",
        }
    }
}

#[cfg(test)]
#[path = "card_words_tests.rs"]
mod tests;
