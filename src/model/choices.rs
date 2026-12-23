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

/// Which sounds the app makes while its user works in another window. While
/// its own is in front it makes them all.
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
pub enum AwaySounds {
    #[default]
    All,
    /// The ones for what can't wait until they come back.
    Urgent,
    Never,
}

/// A level this version doesn't know reads as no sound: whoever chose it
/// wanted fewer than all of them. One never saved is all of them.
impl<'de> Deserialize<'de> for AwaySounds {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match serde_json::Value::deserialize(d)?.as_str() {
            Some("All") => AwaySounds::All,
            Some("Urgent") => AwaySounds::Urgent,
            _ => AwaySounds::Never,
        })
    }
}

/// How the lists of commands show them: a project's, and what a paired
/// computer runs for this one.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum CommandView {
    /// Each command's row in full.
    #[default]
    Full,
    /// The groups and the commands by name.
    Compact,
}

/// Minutes allowed for an incoming approval, and the default for /v1/run.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(try_from = "u16")]
pub struct RemoteTimeout(u16);

impl Default for RemoteTimeout {
    fn default() -> Self {
        Self(10)
    }
}

impl TryFrom<u16> for RemoteTimeout {
    type Error = &'static str;

    fn try_from(minutes: u16) -> Result<Self, Self::Error> {
        match minutes {
            1..=60 => Ok(Self(minutes)),
            _ => Err("Enter a whole number from 1 to 60 minutes."),
        }
    }
}

impl RemoteTimeout {
    pub fn minutes(self) -> u16 {
        self.0
    }

    pub fn duration(self) -> std::time::Duration {
        std::time::Duration::from_secs(u64::from(self.0) * 60)
    }
}

#[cfg(test)]
#[path = "choices_tests.rs"]
mod tests;
