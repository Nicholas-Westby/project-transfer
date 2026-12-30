//! The control API's list of what paired computers run for this one.

use super::Core;
use super::remote_offers::Asking;
use crate::control::commands::{Offered, listed};
use crate::control::ends::{End, with_ends};
use crate::control::http::Reply;
use crate::control::pull::{Here, with_places};
use crate::model::Direction;
use crate::remote_commands::{PULL_FILES, PUSH_FILES, TRANSFER_STATUS};
use serde_json::{Value, json};

impl Core {
    pub(super) async fn list_reply(&self) -> Reply {
        let asked = self.ask_around(Asking::List).await;
        // What a silent computer said earlier may no longer hold.
        let answered = |o: &&Offered| !asked.silent.iter().any(|s| s.id == o.computer);
        let known = self.known_offers();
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
        // Hide the transfer built-ins while transfers are disabled. A direct
        // request for one still explains why it cannot run.
        let off = self.transfers_off().await.is_some();
        let runs = |o: &&Offered| {
            !(off
                && matches!(
                    o.command.builtin.as_deref(),
                    Some(
                        PULL_FILES
                            | PUSH_FILES
                            | TRANSFER_STATUS
                            | crate::remote_commands::COMPARE_PROJECT
                    )
                ))
        };
        let all = known.iter().filter(answered).filter(runs);
        let commands: Vec<Value> = all.map(entry).collect();
        let unreachable: Vec<Value> = asked
            .silent
            .iter()
            .map(|s| json!({ "computer": s.name, "computer_id": s.id, "reason": s.reason }))
            .collect();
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
