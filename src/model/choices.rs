//! Settings of this computer's user that came with proposed commands
//! (`proposals`), kept in `instance.json` with the others
//! (`InstanceSettings`).

use serde::{Deserialize, Deserializer, Serialize};

/// Whether paired computers may propose commands, new ones or changes to
/// the ones this computer runs for them, for its user to accept or reject.
/// On unless turned off: a proposal changes nothing until they accept it.
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
pub enum TakeProposals {
    #[default]
    On,
    Off,
}

/// A value this version doesn't know, such as a choice a newer one added,
/// reads as off: what its user chose let in less than everything, and off
/// lets in nothing they didn't ask for. One never saved is on.
impl<'de> Deserialize<'de> for TakeProposals {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match serde_json::Value::deserialize(d)? {
            serde_json::Value::String(s) if s == "On" => TakeProposals::On,
            _ => TakeProposals::Off,
        })
    }
}

/// Whether the app makes sounds, such as the chime when commands are
/// proposed. Muted, it makes none.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Sounds {
    #[default]
    On,
    Muted,
}

#[cfg(test)]
#[path = "choices_tests.rs"]
mod tests;
