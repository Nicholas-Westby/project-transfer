//! The control API's lists, each as long as the program wants it: what
//! paired computers run for this one, and what a program can push, pull,
//! arrange or read.

use super::Core;
use super::control_run::not_found;
use super::remote_offers::Asking;
use crate::control::brief;
use crate::control::commands::{Offered, listed, none_such};
use crate::control::ends::{End, with_ends};
use crate::control::http::Reply;
use crate::control::pull::{Here, with_places};
use crate::control::query::{BRIEF, Query};
use crate::control::transfer_pick::computer;
use crate::model::{Direction, InstanceId};
use crate::plain::names;
use crate::remote_commands::{COMPARE_PROJECT, PULL_FILES, PUSH_FILES, TRANSFER_STATUS};
use serde_json::{Value, json};

/// What the list at `path` reads after its `?`. None where there is no
/// list.
pub(super) fn takes(path: &str) -> Option<&'static [&'static str]> {
    Some(match path {
        "/v1/commands" => &["computer", "project", "command", BRIEF],
        "/v1/projects" | "/v1/groups" => &["computer", "project", BRIEF],
        "/v1/ignores" => &["computer", "project"],
        "/v1/scratchpad" => &[BRIEF],
        _ => return None,
    })
}

impl Core {
    pub(super) async fn a_list(&self, path: &str, query: &str) -> Reply {
        let query = match Query::read(query, takes(path).unwrap_or_default()) {
            Ok(query) => query,
            Err(reply) => return reply,
        };
        let named = query.get("computer");
        match path {
            "/v1/commands" => self.commands_reply(&query).await,
            "/v1/projects" => {
                let all = self.projects_reply(named).await;
                brief::list(all, &query, brief::projects)
            }
            "/v1/groups" => {
                let all = match named {
                    Some(name) => self.groups_there_reply(name).await,
                    None => self.groups_reply().await,
                };
                brief::list(all, &query, brief::groups)
            }
            "/v1/ignores" => {
                let all = self.ignores_there_reply(named).await;
                brief::list(all, &query, Value::clone)
            }
            _ => brief::list(self.notes_reply(), &query, brief::notes),
        }
    }

    /// The paired computer that `given` names, or None for all of them.
    pub(super) async fn one_of_the_paired(
        &self,
        given: Option<&str>,
    ) -> Result<Option<InstanceId>, Reply> {
        let peers = self.shared.peers.read().await;
        let one = given.map(|_| computer(&peers, given)).transpose()?;
        Ok(one.map(|p| p.id))
    }

    async fn commands_reply(&self, query: &Query) -> Reply {
        let one = match self.one_of_the_paired(query.get("computer")).await {
            Ok(one) => one,
            Err(reply) => return reply,
        };
        // Names say nothing of where a pull writes, which each computer is
        // asked about for each of its projects.
        let asking = match query.brief() {
            true => Asking::Projects,
            false => Asking::List,
        };
        let asked = self.ask_these(asking, one).await;
        // What a silent computer said earlier may no longer hold.
        let answered = |o: &&Offered| !asked.silent.iter().any(|s| s.id == o.computer);
        let known = self.known_offers();
        let (project, command) = (query.get("project"), query.get("command"));
        let wanted = |o: &&Offered| {
            let c = &o.command;
            one.is_none_or(|id| id == o.computer)
                && project.is_none_or(|p| names(p, &c.project_name, c.project))
                && command.is_none_or(|n| names(n, &c.label, c.id))
        };
        // Hide the transfer built-ins while transfers are disabled. A direct
        // request for one still explains why it cannot run.
        let off = self.transfers_off().await.is_some();
        let transfers = [PULL_FILES, PUSH_FILES, TRANSFER_STATUS, COMPARE_PROJECT];
        let runs = |o: &&Offered| {
            let builtin = o.command.builtin.as_deref();
            !(off && builtin.is_some_and(|b| transfers.contains(&b)))
        };
        let all = known.iter().filter(answered).filter(wanted).filter(runs);
        let all: Vec<&Offered> = all.collect();
        if all.is_empty() && (project.is_some() || command.is_some()) {
            let none = none_such(command, query.get("computer"), project);
            return not_found(none, &asked.silent);
        }
        let unreachable: Vec<Value> = asked.silent.iter().map(|s| s.listed()).collect();
        if query.brief() {
            let mut out = brief::commands(all.into_iter(), &unreachable);
            // Whose there are: a program that proposes reads them first.
            let mut wishes: Vec<&str> = asked.preferences().map(|(_, name, _)| name).collect();
            wishes.sort_unstable();
            if !wishes.is_empty() {
                out["proposal_preferences"] = json!(wishes);
            }
            return Reply::json(200, &out);
        }
        let projects = self.shared.projects.read().await.clone();
        let new_under = self.shared.settings.read().await.projects_folder.clone();
        let me = self.end_here().await;
        let entry = |o: &Offered| {
            let there = End {
                id: o.computer,
                name: o.computer_name.clone(),
            };
            match o.command.builtin.as_deref() {
                Some(PULL_FILES) => {
                    let here = Here {
                        projects: &projects,
                        projects_folder: &new_under,
                    };
                    let entry = with_places(listed(o), o, &here, asked.pull_goes_by(o));
                    with_ends(entry, Direction::Pull, &me, &there)
                }
                Some(PUSH_FILES) => with_ends(listed(o), Direction::Push, &me, &there),
                _ => listed(o),
            }
        };
        let commands: Vec<Value> = all.into_iter().map(entry).collect();
        let mut out = json!({ "commands": commands, "unreachable": unreachable });
        let mut wishes: Vec<Value> = asked
            .preferences()
            .map(|(id, name, said)| {
                json!({ "computer": name, "computer_id": id, "preferences": said })
            })
            .collect();
        // The same from one call to the next.
        wishes.sort_by_key(|w| w["computer_id"].to_string());
        if !wishes.is_empty() {
            out["proposal_preferences"] = json!(wishes);
        }
        Reply::json(200, &out)
    }

    /// This computer, as the end of a transfer.
    pub(super) async fn end_here(&self) -> End {
        let settings = self.shared.settings.read().await;
        End {
            id: settings.id,
            name: settings.name.clone(),
        }
    }
}
