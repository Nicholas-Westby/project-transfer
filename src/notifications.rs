//! A paired computer can send plain text. Only the receiver supplies
//! the sender name, time, sound and controls around it.
use crate::model::InstanceId;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Info,
    Success,
    Urgent,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Info, Self::Success, Self::Urgent];

    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "Info",
            Self::Success => "Success",
            Self::Urgent => "Urgent",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum Sound {
    #[default]
    Chimes,
    Spoken,
    Silent,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct Preferences {
    pub enabled: bool,
    pub sound: Sound,
}

// Older installations have no preference yet. If a newer version
// saved a restriction we don't recognize, err on the side of quiet.
impl<'de> Deserialize<'de> for Preferences {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        Ok(Self {
            enabled: v["enabled"].as_bool().unwrap_or(false),
            sound: serde_json::from_value(v["sound"].clone()).unwrap_or(Sound::Silent),
        })
    }
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: true,
            sound: Sound::Chimes,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Notification {
    #[serde(rename = "type", default)]
    pub kind: Kind,
    pub subject: String,
    pub message: String,
}

impl Notification {
    /// Checked on both computers, including for a direct peer request.
    pub fn checked(mut self) -> Result<Self, String> {
        // An untrusted frame can be much larger than a notification.
        // Bound the work before normalizing line endings or scanning text.
        if self.subject.len() > 4 * 120 || self.message.len() > 4 * 2000 {
            return Err(
                "Use at most 120 characters for the subject and 2,000 for the message.".into(),
            );
        }
        if self.message.contains('\r') {
            self.message = self.message.replace("\r\n", "\n");
        }
        for (field, text, max, lines) in [
            ("subject", &mut self.subject, 120, 1),
            ("message", &mut self.message, 2000, 32),
        ] {
            if text.chars().count() > max {
                return Err(format!("Keep the {field} to {max} characters or fewer."));
            }
            if text.split('\n').count() > lines {
                return Err(if lines == 1 {
                    "Keep the subject to one line.".into()
                } else {
                    format!("Keep the message to {lines} lines or fewer.")
                });
            }
            if !text
                .chars()
                .any(|c| !c.is_whitespace() && !crate::proposals::shows_nothing(c))
            {
                return Err(format!("Give the notification a {field}."));
            }
            if text.chars().any(|c| {
                (c.is_control() && c != '\n')
                    || matches!(c, '\u{2028}' | '\u{2029}')
                    || (crate::proposals::shows_nothing(c)
                        && !matches!(c, '\u{200c}' | '\u{200d}' | '\u{fe0e}' | '\u{fe0f}'))
            }) || crate::proposals::stacked(text).is_some()
            {
                return Err(format!(
                    "Remove control characters, hidden text or stacked marks from the {field}."
                ));
            }
            *text = text.trim().to_owned();
        }
        Ok(self)
    }
}

/// Local session data only. Never persisted or written to activity logs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Received {
    pub id: Uuid,
    pub from: InstanceId,
    pub name: String,
    pub at_ms: i64,
    pub note: Notification,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum Delivery {
    Received(Uuid),
    Invalid(String),
    Disabled,
    Later { retry_after_s: u64 },
}
