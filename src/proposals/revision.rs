//! A local draft. Only the receiving window can supply it. The proposal
//! and the grants and steps it was based on must still match on acceptance.
use super::{Options, Shown, What, current, shown_hash, text};
use crate::command_text::CommandText;
use crate::input_types::CustomType;

#[derive(Clone, Debug, PartialEq)]
pub struct Revision {
    pub base: String,
    pub text: CommandText,
    pub remote: bool,
    pub gated: bool,
    /// The group a new command goes in, if any, as it was proposed.
    pub group: String,
}

impl Revision {
    /// The item as it was proposed, whose command needs an approval for
    /// each run already if `gated`.
    pub fn new(s: &Shown, options: &Options, gated: bool) -> Self {
        Self {
            base: s.hash.clone(),
            text: s.after.clone(),
            remote: !options.no_direct,
            gated: gated || options.approval,
            group: options.group.clone(),
        }
    }

    pub fn reviewed(&self) -> impl std::hash::Hash {
        let text = shown_hash(&self.text);
        (text, self.remote, self.gated, self.group.clone())
    }

    pub fn check(
        &self,
        what: &What,
        s: &Shown,
        custom: &[CustomType],
    ) -> Result<CommandText, String> {
        if self.base != s.hash {
            return Err("This changed while you were revising it. Discard the revision and review the proposal again.".into());
        }
        // The host may require approval, never turn a file grant into a
        // script, rename it or change its recipient.
        if what.built_in().is_some() {
            let mut same = self.text.clone();
            if *what == What::Environment {
                same.minimum_s = s.after.minimum_s;
            }
            if !self.remote || same != s.after {
                return Err("Only the approval setting can change for a file transfer.".into());
            }
            return Ok(self.text.clone());
        }
        let mut saved = self.text.tidied();
        // The name it has is its user's to keep, however it is.
        let was = s.before.as_ref().map(|before| &before.label);
        let given = was != Some(&saved.label);
        let name = given.then(|| text::label(&saved.label)).flatten();
        if let Some(why) = name.or_else(|| text::description(&self.text.description)) {
            return Err(why);
        }
        if given {
            saved.label = text::tidy_label(&saved.label);
            if was != Some(&saved.label) {
                super::parts::available(&saved.label)?;
            }
        }
        match what {
            What::New(_) | What::Change(_) => {
                if let Some(why) = text::line(&saved.line) {
                    return Err(why);
                }
                saved.local.validate()?;
                let (types, gone) = current(&saved.types, custom);
                if !gone.is_empty() || types != saved.types {
                    return Err("An input type changed. Choose the type again.".into());
                }
            }
            What::NewChain(_) | What::ChangeChain(_)
                if saved.line.is_empty() && saved.local.empty() => {}
            _ => return Err("This item cannot be revised.".into()),
        }
        Ok(saved)
    }
}

#[cfg(test)]
#[path = "revision_tests.rs"]
mod tests;
