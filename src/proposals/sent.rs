//! Proposals as the computer that made them keeps them: what each item
//! was, and where it stands as the other computer last said.

use super::text::tidy_reply;
use super::{Heard, ProposalId, State};
use crate::model::{CommandId, InstanceId, Project, ProjectId};
use crate::transfer::link::same_name;
use serde::{Deserialize, Serialize};

/// What kind of item a computer proposed, as it tells it.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Kind {
    CreateProject,
    EditProject,
    Groups,
    Ignores,
    New,
    Change,
    NewChain,
    ChangeChain,
    Delete,
    PullFiles,
    PushFiles,
    Environment,
}

impl Kind {
    /// As the control API says it.
    pub fn word(self) -> &'static str {
        match self {
            Kind::CreateProject => "create_project",
            Kind::EditProject => "edit_project",
            Kind::Groups => "groups",
            Kind::Ignores => "ignores",
            Kind::New => "new",
            Kind::Change => "change",
            Kind::NewChain => "new_chain",
            Kind::ChangeChain => "change_chain",
            Kind::Delete => "delete",
            Kind::PullFiles => "pull_files",
            Kind::PushFiles => "push_files",
            Kind::Environment => "environment",
        }
    }
}

/// One item of a proposal a program on this computer made.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SentItem {
    pub kind: Kind,
    /// Zero for a new project whose id this computer doesn't go by
    /// (`Sent::hear`).
    pub project: ProjectId,
    pub project_name: String,
    /// The command's name: the one proposed, or the one it has there now.
    pub name: String,
    /// The command a change is to, or the one an accepted item made.
    #[serde(default)]
    pub command: Option<CommandId>,
    pub state: State,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rejection_reason: String,
}

/// A proposal a program on this computer made to a paired computer.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Sent {
    pub id: ProposalId,
    pub to: InstanceId,
    pub to_name: String,
    pub at_ms: i64,
    pub items: Vec<SentItem>,
    #[serde(default)]
    pub reply: String,
    /// When the other computer last said where it stands.
    #[serde(default)]
    pub heard_at_ms: Option<i64>,
    /// When this computer learned that nothing of it waits any more.
    #[serde(default)]
    pub done_at_ms: Option<i64>,
    /// The other computer no longer knows it: it forgot it, or was set up
    /// again.
    #[serde(default)]
    pub gone: bool,
    /// It is gone because the other computer no longer pairs with this one.
    #[serde(default)]
    pub unpaired: bool,
}

impl Sent {
    pub fn waiting(&self) -> bool {
        !self.gone && self.items.iter().any(|i| i.state.waiting())
    }

    /// Takes in what the other computer just said, its reply held to the
    /// rules a reply travels by, as that computer may be changed to send
    /// anything. `here` are this computer's projects. Returns whether that
    /// decided something this computer didn't know of yet.
    pub fn hear(&mut self, heard: &Heard, now_ms: i64, here: &[Project]) -> bool {
        // A poll sent before a withdrawal or decision can arrive after it.
        // A decided item never changes again, so its old reply is stale too.
        let mut pairs = self.items.iter().zip(&heard.items);
        if self.gone || pairs.any(|(mine, now)| !mine.state.waiting() && mine.state != *now) {
            return false;
        }
        let mut news = false;
        let (to, asked_ms) = (self.to, self.at_ms);
        let came_since = |p: &Project| {
            let last = p.last_transfer.as_ref();
            last.is_some_and(|t| t.peer == to && t.at_ms >= asked_ms)
        };
        for (at, (mine, now)) in self.items.iter_mut().zip(&heard.items).enumerate() {
            if mine.state != *now {
                news = true;
                mine.state = *now;
                if *now == State::Rejected
                    && let Some(item) = heard.about.get(at)
                {
                    mine.rejection_reason = tidy_reply(&item.rejection_reason);
                }
                if mine.kind == Kind::CreateProject
                    && *now == State::Applied
                    && let Some(item) = heard.about.get(at)
                {
                    // No new one has the id of another project here, and the
                    // program would push or pull that one by it. One that the
                    // two exchanged since is the new one, by whatever name.
                    let other = |p: &Project| !same_name(&p.name, &mine.name) && !came_since(p);
                    let taken = here.iter().any(|p| p.id == item.project && other(p));
                    mine.project = match taken {
                        true => ProjectId::nil(),
                        false => item.project,
                    };
                }
                if let State::Accepted { command } = now {
                    mine.command = Some(*command);
                }
            }
        }
        self.reply = tidy_reply(heard.own_reply.as_ref().unwrap_or(&heard.reply));
        self.heard_at_ms = Some(now_ms);
        if !self.waiting() && self.done_at_ms.is_none() {
            self.done_at_ms = Some(now_ms);
        }
        news
    }

    /// Takes in what the other computer answers when asked to take the
    /// proposal back, and returns how many items that withdrew. Others that
    /// waited when this computer last heard may have been decided since.
    pub fn hear_withdrawn(&mut self, heard: &Heard, now_ms: i64, here: &[Project]) -> usize {
        let before: Vec<State> = self.items.iter().map(|i| i.state).collect();
        self.hear(heard, now_ms, here);
        let after = self.items.iter().map(|i| i.state);
        let withdrawn = |(was, now): &(State, State)| now != was && *now == State::Withdrawn;
        before.into_iter().zip(after).filter(withdrawn).count()
    }

    /// As the control API says where the whole of it stands.
    pub fn word(&self) -> &'static str {
        if self.gone {
            return "gone";
        }
        if self.waiting() {
            return "waiting";
        }
        let all = |state: State| self.items.iter().all(|i| i.state == state);
        match (all(State::Withdrawn), all(State::TurnedAway)) {
            (true, _) => "withdrawn",
            (_, true) => "turned_away",
            _ => "decided",
        }
    }
}
