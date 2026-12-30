//! What else a proposed item says as a program writes it: how the command
//! is to run and where its row goes, and the rules of an item that edits
//! ignore rules.

use crate::ignore_rules::{Conditional, ProjectIgnores, trim};
use crate::proposals::{IgnoreEdit, Options};
use serde::Deserialize;
use std::num::NonZeroU32;

/// The options of an item, each as the program gave it.
pub(super) struct SentOptions {
    pub require_approval: Option<bool>,
    pub rate_limit_seconds: Option<NonZeroU32>,
    pub hide_script: Option<bool>,
    pub run_directly: Option<bool>,
    pub group: Option<String>,
}

impl SentOptions {
    /// As they travel. A change only makes a command stricter: what it has
    /// already is its user's to take back.
    pub fn read(self, is_change: bool) -> Result<Options, String> {
        let loosens = [
            ("require_approval", self.require_approval == Some(false)),
            ("hide_script", self.hide_script == Some(false)),
            ("run_directly", self.run_directly == Some(true)),
        ];
        let loosens = loosens.iter().find(|(_, does)| is_change && *does);
        if let Some((name, _)) = loosens {
            return Err(format!(
                "A change can't loosen \"{name}\": only that computer's user does. Leave it out."
            ));
        }
        let group = self.group.unwrap_or_default();
        Ok(Options {
            approval: self.require_approval.unwrap_or_default(),
            every_s: self.rate_limit_seconds,
            hidden: self.hide_script.unwrap_or_default(),
            no_direct: self.run_directly == Some(false),
            group: group.trim().to_string(),
        })
    }
}

/// `"ignores"`: the rules to add to the project's own and to take off them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SentRules {
    #[serde(default)]
    add: Vec<SentRule>,
    #[serde(default)]
    remove: Vec<SentRule>,
}

/// A pattern, or one with the file that has to be beside what it leaves
/// out.
#[derive(Deserialize)]
#[serde(
    untagged,
    expecting = "a rule is a pattern, or {\"pattern\": ..., \"alongside\": ...}"
)]
enum SentRule {
    Plain(String),
    Alongside { pattern: String, alongside: String },
}

impl SentRules {
    pub fn read(self) -> IgnoreEdit {
        let list = |rules: Vec<SentRule>| {
            let mut list = ProjectIgnores::default();
            for rule in rules {
                match rule {
                    SentRule::Plain(pattern) => list.patterns.push(trim(&pattern).to_string()),
                    SentRule::Alongside { pattern, alongside } => {
                        list.conditional
                            .push(Conditional::new(&pattern, &alongside));
                    }
                }
            }
            list
        };
        IgnoreEdit {
            add: list(self.add),
            remove: list(self.remove),
        }
    }
}
