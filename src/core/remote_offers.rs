//! What paired computers say they run for this one: asked for, and kept
//! as each last said it. The control API lists and picks commands from it.

use super::{Core, lock};
use crate::control::commands::{ASK_WAIT, LEFT_ALONE, Offered};
use crate::control::pull::Theirs;
use crate::model::{InstanceId, ProjectId};
use crate::protocol::{ProjectSummary, RemoteCommand, RemoteProject, Request, Response};
use crate::remote_commands::pull_offers;
use anyhow::bail;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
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

/// What `ask_around` asks for.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Asking {
    /// The list: every computer, and of each also what a pull of the
    /// projects it offers `Pull files` for goes by.
    List,
    /// A run by name: not the computers that didn't answer a moment ago.
    Run,
}

/// What a computer said, asked for the list, of the projects whose files
/// it lets this one pull.
#[derive(Default)]
pub(super) struct PullsFrom {
    projects: Vec<ProjectSummary>,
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

/// What is asked about one project at a time: the connection to a
/// computer. A trait, so that a test can stand in for one that stops
/// answering.
pub(super) trait SaysOfProjects: Send {
    fn of(&mut self, project: ProjectId) -> impl Future<Output = anyhow::Result<Response>> + Send;
}

impl SaysOfProjects for crate::net::Connection {
    async fn of(&mut self, project: ProjectId) -> anyhow::Result<Response> {
        self.request(&Request::ProjectInfo { project }).await
    }
}

/// What a computer says of each of `projects` when `ask` asks it, one
/// after another, with `wait` for all of them together, and whether it
/// said all of it. What it didn't say in time, or once the connection
/// broke, is told as unknown for those projects alone, each with why.
pub(super) async fn pulls_go_by(
    name: &str,
    projects: Vec<ProjectId>,
    wait: Duration,
    ask: &mut impl SaysOfProjects,
) -> (HashMap<ProjectId, Result<RemoteProject, String>>, bool) {
    let by = tokio::time::Instant::now() + wait;
    let mut infos = HashMap::new();
    // Why the rest can't be asked, once something stopped the asking.
    let mut stopped: Option<String> = None;
    for project in projects {
        // Offered twice, it is asked about once.
        if infos.contains_key(&project) {
            continue;
        }
        if let Some(why) = &stopped {
            infos.insert(project, Err(why.clone()));
            continue;
        }
        let said = match tokio::time::timeout_at(by, ask.of(project)).await {
            Ok(Ok(answer)) => of_project(name, answer),
            lost => {
                let why = match lost {
                    Ok(_) => format!(
                        "The connection to {name} broke before it said what a pull goes by. \
                         Ask for the list again."
                    ),
                    Err(_) => format!(
                        "{name} didn't say in time what a pull goes by. Ask for the list again."
                    ),
                };
                stopped = Some(why.clone());
                Err(why)
            }
        };
        infos.insert(project, said);
    }
    let whole = stopped.is_none();
    (infos, whole)
}

/// What `name` answered when asked about one project, or why that says
/// nothing of where a pull would write.
fn of_project(name: &str, answer: Response) -> Result<RemoteProject, String> {
    match answer {
        Response::ProjectInfo(Some(info)) => Ok(info),
        Response::ProjectInfo(None) => Err(format!(
            "{name} no longer has the project. Ask for the list again."
        )),
        Response::Refused { reason } => Err(reason),
        _ => Err(format!(
            "{name} didn't say what folders the project has. Update Project Transfer on both \
             computers."
        )),
    }
}

impl Core {
    /// Asks paired computers what they run for this one, and says which
    /// didn't answer.
    pub(super) async fn ask_around(&self, asking: Asking) -> Asked {
        let peers: Vec<(InstanceId, String)> = {
            let peers = self.shared.peers.read().await;
            peers.iter().map(|p| (p.id, p.name.clone())).collect()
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
        let (projects, offered) = match said {
            Response::Status {
                projects,
                remote_commands,
                ..
            } => (projects, remote_commands),
            Response::Refused { reason } => bail!("{reason}"),
            _ => (Vec::new(), None),
        };
        let pulled = pull_offers(offered.as_deref().unwrap_or_default());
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
        Ok(PullsFrom { projects, infos })
    }

    /// Records what `peer` just said it runs for this computer; None when
    /// its version runs nothing for anyone.
    pub(super) fn offers(&self, peer: InstanceId, commands: Option<Vec<RemoteCommand>>) {
        self.silences.answered(peer);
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
