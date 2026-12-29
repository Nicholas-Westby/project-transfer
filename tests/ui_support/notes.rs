//! Notes for the tests and screens of the scratchpad.

use project_transfer::model::InstanceId;
use project_transfer::scratchpad::{Author, Entry, Note};

/// The note `n`, which the computer `sender` sent, or else the user of this
/// one wrote.
pub fn note(n: u128, sender: Option<(InstanceId, &str)>, name: &str, text: &str) -> Entry {
    let by = match sender {
        Some((id, name)) => Author::Computer {
            id,
            name: name.into(),
        },
        None => Author::User,
    };
    let mut note = Entry::new(by, texts(name, text), vec![], 0);
    note.id = uuid::Uuid::from_u128(n);
    note
}

pub fn texts(name: &str, text: &str) -> Note {
    Note {
        name: name.into(),
        text: text.into(),
    }
}
