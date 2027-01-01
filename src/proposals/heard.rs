//! What a computer that proposed something hears of it when it asks: where
//! each item stands, its name, and what this computer's user wrote.

use super::{
    ChainChange, Change, Heard, NewChain, NewCommand, Received, SentItem, State, What, command,
    command_name, offered, text,
};
use crate::model::Project;

impl Received {
    /// What the computer that proposed it hears when it asks, its items
    /// named as `projects` name them now.
    pub fn heard(&self, projects: &[Project]) -> Heard {
        let about = self.items.iter().map(|i| SentItem {
            kind: i.kind(),
            project: i.project,
            project_name: match &i.what {
                // Here under no id yet, or it is called by what it was given.
                What::Project(_) => command_name(i, projects),
                _ => projects
                    .iter()
                    .find(|p| p.id == i.project)
                    .map_or_else(String::new, |p| p.name.clone()),
            },
            name: match &i.what {
                // The name a command has now is that computer's to know
                // only while the command runs for it.
                What::Change(Change { command: id, .. })
                | What::ChangeChain(ChainChange { command: id, .. }) => {
                    match offered(projects, i, *id, self.from) {
                        Some(cmd) => cmd.label.clone(),
                        None if command(projects, i, *id).is_some() => {
                            "A command that no longer runs for this computer".into()
                        }
                        None => "A command that is gone".into(),
                    }
                }
                What::Delete { label, .. } => label.clone(),
                // So is the name that its user gave a new one.
                What::New(NewCommand { label, .. }) | What::NewChain(NewChain { label, .. }) => {
                    let saved = match i.state {
                        State::Accepted { command } => offered(projects, i, command, self.from),
                        _ => None,
                    };
                    saved.map_or(label, |c| &c.label).clone()
                }
                What::Project(e) => {
                    let new = e.name.clone();
                    new.unwrap_or_else(|| command_name(i, projects))
                }
                _ => command_name(i, projects),
            },
            command: match (&i.what, i.state) {
                (_, State::Accepted { command }) => Some(command),
                (What::Change(c), _) => Some(c.command),
                (What::ChangeChain(c), _) => Some(c.command),
                (What::Delete { command, .. }, _) => Some(*command),
                _ => None,
            },
            state: i.state,
            rejection_reason: i.rejection_reason.clone(),
        });
        let (reply, own_reply) = self.replies();
        Heard {
            items: self.items.iter().map(|i| i.state).collect(),
            reply,
            own_reply,
            about: about.collect(),
        }
    }

    /// The reply with the reason for each rejected item, and the one its user
    /// wrote where that isn't the same.
    fn replies(&self) -> (String, Option<String>) {
        let numbered = (1..).zip(&self.items);
        let reasons = numbered.filter(|(_, i)| !i.rejection_reason.is_empty());
        let reasons: Vec<String> = reasons
            .map(|(n, i)| format!("Item {n}: {}", i.rejection_reason))
            .collect();
        if reasons.is_empty() {
            return (self.reply.clone(), None);
        }
        let all = format!("{} {}", self.reply, reasons.join(" "));
        (text::tidy_reply(all.trim_start()), Some(self.reply.clone()))
    }
}

#[cfg(test)]
#[path = "heard_tests.rs"]
mod tests;
