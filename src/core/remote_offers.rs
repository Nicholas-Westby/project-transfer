//! What paired computers say they run for this one: asked for, and kept
//! as each last said it. The control API lists and picks commands from it.

use super::remote_offers_pulls::pulls_go_by;
use super::{Core, lock};
use crate::control::commands::{ASK_WAIT, LEFT_ALONE, Offered};
use crate::control::projects::Computer;
use crate::control::pull::Theirs;
use crate::model::{InstanceId, Permissions, ProjectId};
use crate::protocol::{ProjectSummary, RemoteCommand, RemoteProject, Request, Response};
use crate::remote_commands::{PUSH_FILES, pull_offers};
use anyhow::bail;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::time::timeout;

/// The computers that didn't answer when last asked, and when that was.
#[derive(Clone, Default)]
pub(super) struct Silences(Arc<Mutex<HashMap<InstanceId, Instant>>>);

impl Silences {
    pub(super) fn note(&self, id: InstanceId, now: Instant) {
        lock(&self.0).insert(id, now);
    }

    pub(super) fn left_alone(&self, id: InstanceId, now: Instant) -> bool {
        let at = lock(&self.0).get(&id).copied();
        at.is_some_and(|at| now.saturating_duration_since(at) < LEFT_ALONE)
    }

    pub(super) fn answered(&self, id: InstanceId) {
        lock(&self.0).remove(&id);
    }
}

/// A paired computer that didn't say what it runs for this one.
pub(super) struct Silent {
    pub(super) id: InstanceId,
    pub(super) name: String,
    pub(super) reason: String,
}

impl Silent {
    /// How a list of the control API names it.
    pub(super) fn listed(&self) -> Value {
        json!({ "computer": self.name, "computer_id": self.id, "reason": self.reason })
    }
}

/// What `ask_around` asks for.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Asking {
    /// The list: every computer, and of each also what a pull of the
    /// projects it offers `Pull files` for goes by.
    List,
    /// What can be pushed and pulled: every computer.
    Projects,
    /// A run by name: not the computers that didn't answer a moment ago.
    Run,
}

/// What a computer said, asked for the list, of the projects whose files
/// it lets this one pull.
#[derive(Default)]
pub(super) struct PullsFrom {
    name: String,
    /// What it lets this computer do.
    allows: Permissions,
    /// How its user likes proposed commands to be made.
    preferences: String,
    projects: Vec<ProjectSummary>,
    /// The projects it lets this computer pull through `Pull files`.
    offers: Vec<ProjectId>,
    pushes: Vec<ProjectId>,
    /// Each such project by its id there, or why that computer didn't
    /// say what it has of it.
    infos: HashMap<ProjectId, Result<RemoteProject, String>>,
}

/// What asking around brought.
pub(super) struct Asked {
    pub(super) silent: Vec<Silent>,
    pulls: HashMap<InstanceId, PullsFrom>,
}

impl Asked {
    /// The computers that answered whose users say how they like proposed
    /// commands to be made, each with its name and what they say.
    pub(super) fn preferences(&self) -> impl Iterator<Item = (InstanceId, &str, &str)> {
        let all = self.pulls.iter();
        let all = all.map(|(id, from)| (*id, from.name.as_str(), from.preferences.as_str()));
        all.filter(|(.., said)| !said.is_empty())
    }

    /// What each computer that answered said of itself, in the order
    /// they are paired.
    pub(super) fn computers(&self, order: &[InstanceId]) -> Vec<Computer<'_>> {
        let said = order
            .iter()
            .filter_map(|id| Some((*id, self.pulls.get(id)?)));
        said.map(|(id, from)| Computer {
            id,
            name: &from.name,
            allows: from.allows,
            projects: &from.projects,
            pull_offers: &from.offers,
            push_offers: &from.pushes,
        })
        .collect()
    }

    /// What the computer that keeps `cmd`, a `Pull files`, said just now
    /// that a pull goes by, or why there is no saying where it writes.
    pub(super) fn pull_goes_by(&self, cmd: &Offered) -> Result<Theirs<'_>, String> {
        let from = self.pulls.get(&cmd.computer);
        let said = from.and_then(|f| Some((f, f.infos.get(&cmd.command.project)?)));
        match said {
            Some((from, Ok(info))) => Ok(Theirs {
                projects: &from.projects,
                info,
            }),
            Some((_, Err(why))) => Err(why.clone()),
            // Heard of between asking and listing, by the window's own asking.
            None => Err(format!(
                "{} wasn't asked about this project yet. Ask for the list again.",
                cmd.computer_name
            )),
        }
    }
}

impl Core {
    /// Asks paired computers what they run for this one, and says which
    /// didn't answer.
    pub(super) async fn ask_around(&self, asking: Asking) -> Asked {
        self.ask_these(asking, None).await
    }

    /// The same of the paired computer `one` alone, where that is given.
    /// The others would only hold a program up.
    pub(super) async fn ask_these(&self, asking: Asking, one: Option<InstanceId>) -> Asked {
        let peers: Vec<(InstanceId, String)> = {
            let peers = self.shared.peers.read().await;
            let these = peers.iter().filter(|p| one.is_none_or(|id| id == p.id));
            these.map(|p| (p.id, p.name.clone())).collect()
        };
        let quickly = asking == Asking::Run;
        let waiting: Vec<_> = peers
            .iter()
            .map(|(id, name)| {
                if quickly && self.silences.left_alone(*id, Instant::now()) {
                    return None;
                }
                let (core, id, name) = (self.clone(), *id, name.clone());
                Some(tokio::spawn(async move {
                    let asked = core.ask_offer(id, &name, asking).await;
                    // Noted here, not by whoever waits: a program whose
                    // time ran out first has stopped waiting by now.
                    if asked.is_err() {
                        core.silences.note(id, Instant::now());
                    }
                    asked
                }))
            })
            .collect();
        let (mut silent, mut pulls) = (Vec::new(), HashMap::new());
        for ((id, name), asked) in peers.into_iter().zip(waiting) {
            let Some(asked) = asked else {
                let reason = "It didn't answer a moment ago, so it wasn't asked again.".into();
                silent.push(Silent { id, name, reason });
                continue;
            };
            let reason = match asked.await {
                Ok(Ok(from)) => {
                    pulls.insert(id, from);
                    continue;
                }
                Ok(Err(e)) => format!("{e:#}"),
                Err(e) => format!("Asking it stopped: {e}"),
            };
            silent.push(Silent { id, name, reason });
        }
        Asked { silent, pulls }
    }

    /// Asks `peer` what it runs for this computer, and remembers it. For
    /// the list it is also asked, as a pull asks it, about each project
    /// whose files it lets this computer pull.
    async fn ask_offer(
        &self,
        peer: InstanceId,
        name: &str,
        asking: Asking,
    ) -> anyhow::Result<PullsFrom> {
        let reached = async {
            let mut conn = self.connect(peer).await?;
            let said = conn.request(&Request::Status).await?;
            anyhow::Ok((conn, said))
        };
        let Ok(reached) = timeout(ASK_WAIT, reached).await else {
            bail!("It didn't answer within {} seconds.", ASK_WAIT.as_secs());
        };
        let (mut conn, said) = reached?;
        let (allows, projects, offered, preferences) = match said {
            Response::Status {
                allows,
                projects,
                remote_commands,
                proposal_preferences,
                ..
            } => (allows, projects, remote_commands, proposal_preferences),
            Response::Refused { reason } => bail!("{reason}"),
            _ => Default::default(),
        };
        let pulled = pull_offers(offered.as_deref().unwrap_or_default());
        let offers = pulled.clone();
        let pushes = crate::remote_commands::push_offers(offered.as_deref().unwrap_or_default());
        // Kept as soon as it is said. What follows only tells where a
        // pull would write, and must not cost what the computer runs.
        self.offers(peer, offered);
        let (mut infos, mut whole) = (HashMap::new(), true);
        if asking == Asking::List {
            (infos, whole) = pulls_go_by(name, pulled, ASK_WAIT, &mut conn).await;
        }
        // One that broke or stopped answering is only dropped.
        if whole {
            conn.close().await;
        }
        Ok(PullsFrom {
            name: name.to_string(),
            allows,
            preferences,
            projects,
            offers,
            pushes,
            infos,
        })
    }

    /// Records what `peer` just said it runs for this computer; None when
    /// its version runs nothing for anyone.
    pub(super) fn offers(&self, peer: InstanceId, commands: Option<Vec<RemoteCommand>>) {
        self.silences.answered(peer);
        // A chain past what one may be, which no version makes, is left out
        // rather than drawn: it could be as deep or as long as it likes.
        let fits = |c: &RemoteCommand| {
            c.chain
                .as_ref()
                .is_none_or(|o| o.chain.check_shape().is_ok())
        };
        let commands = commands.map(|mut all| {
            all.retain(fits);
            all
        });
        self.ui.update(|s| {
            let had = s.remote_commands.get(&peer);
            if had != commands.as_ref() {
                match commands {
                    Some(list) => s.remote_commands.insert(peer, list),
                    None => s.remote_commands.remove(&peer),
                };
            }
        });
    }

    /// What paired computers last said they run for this one.
    pub(super) fn known_offers(&self) -> Vec<Offered> {
        let s = self.ui.lock();
        let mut all = Vec::new();
        // In the order the computers are listed, so a list reads the same
        // from one call to the next.
        for v in &s.peers {
            let known = s.remote_commands.get(&v.peer.id);
            for c in known.into_iter().flatten() {
                all.push(Offered {
                    computer: v.peer.id,
                    computer_name: v.peer.name.clone(),
                    command: c.clone(),
                });
            }
        }
        all
    }
}

impl super::UiState {
    /// Whether a push of `project` to `peer` goes by Push files alone, which
    /// takes files and no description.
    pub(super) fn takes_files_alone(&self, peer: InstanceId, project: ProjectId) -> bool {
        let may = self.peer(peer).map(|p| p.peer.granted.may_push_to_me);
        let all = self.project(project).zip(self.remote_commands.get(&peer));
        let offers = all
            .map(|(p, all)| self.for_project(p, all))
            .unwrap_or_default();
        let push = |c: &&RemoteCommand| c.builtin.as_deref() == Some(PUSH_FILES);
        may == Some(false) && offers.iter().any(push)
    }

    /// Match the remote rows to a project the same way in Organize and the API.
    pub(crate) fn for_project<'a>(
        &self,
        project: &crate::model::Project,
        all: &'a [RemoteCommand],
    ) -> Vec<&'a RemoteCommand> {
        use crate::transfer::link::same_name;
        let id = project.id;
        let name = &project.name;
        let named = |c: &&RemoteCommand| same_name(&c.project_name, name);
        let one_here = self
            .projects
            .iter()
            .filter(|p| same_name(&p.name, name))
            .count()
            == 1;
        let belongs = |c: &&RemoteCommand| {
            let one_there = all.iter().filter(named).all(|o| o.project == c.project);
            let new_here = self.project(c.project).is_none();
            c.project == id || (named(c) && one_here && one_there && new_here)
        };
        all.iter().filter(belongs).collect()
    }
}
