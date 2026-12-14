//! Names another computer chose, made plain where this computer takes them
//! in. Any device on the network can announce a name, and a paired computer
//! may be changed to send anything. Its names stand in sentences and beside
//! its own words, where a character that shows nothing or turns the text
//! around could make one name pass for another, or for words of this app's.
//! This computer's own names stay as its user typed them.

use crate::proposals::{MAX_LABEL_CHARS, tidy};
use uuid::Uuid;

/// The most characters kept of a name another computer chose: as many as
/// a command's name in a proposal may have.
pub const MAX_NAME_CHARS: usize = MAX_LABEL_CHARS;

/// A computer's name as this one keeps it.
pub fn computer(name: &str, id: Uuid) -> String {
    or_unnamed(name, "computer", id)
}

/// A project's name as this computer keeps it.
pub fn project(name: &str, id: Uuid) -> String {
    or_unnamed(name, "project", id)
}

/// A folder's name as this computer keeps it.
pub fn folder(name: &str, id: Uuid) -> String {
    or_unnamed(name, "folder", id)
}

/// A command's name as this computer keeps it.
pub fn command(label: &str, id: Uuid) -> String {
    or_unnamed(label, "command", id)
}

/// `name` on one line, without control characters or any that show
/// nothing or steer the text around them, odd spaces as plain ones, and
/// at most `MAX_NAME_CHARS` long.
pub fn name(name: &str) -> String {
    tidy(name, MAX_NAME_CHARS)
}

/// Whether two names read the same: case, spaces at either end and what
/// `name` leaves out aside, so a name kept from before still matches the
/// same name made plain. A name that shows nothing matches none.
pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (name(a), name(b));
    !a.is_empty() && a.to_lowercase() == b.to_lowercase()
}

/// Whether `given` names the thing called `name` with id `id`: by the id,
/// or by the name as it reads, whatever its case. What reads as an id is
/// taken as one and nothing else, so a command another computer names
/// after this one's id never answers to it.
pub fn names(given: &str, name: &str, id: Uuid) -> bool {
    let given = given.trim();
    match Uuid::parse_str(given) {
        Ok(asked) => asked == id,
        Err(_) => same(given, name),
    }
}

/// `raw` made plain, or when nothing of it shows, what it names and the
/// start of its id, which keeps two such apart.
fn or_unnamed(raw: &str, what: &str, id: Uuid) -> String {
    let plain = name(raw);
    if !plain.is_empty() {
        return plain;
    }
    let start: String = id.simple().to_string().chars().take(8).collect();
    format!("Unnamed {what} {start}")
}

#[cfg(test)]
#[path = "plain_tests.rs"]
mod tests;
