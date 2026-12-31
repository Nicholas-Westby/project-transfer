//! A one-use local decision. The waiting task owns the request and the
//! values. Disconnect, Stop, a timeout or a dropped task removes the sheet.
use super::alerts::Alert;
use super::history_files::{Seen, smaller};
use super::{Core, StateHandle};
use crate::chain::{Chain, Ready, Shown};
use crate::model::{Command, InstanceId, Project, ProjectId};
use crate::net::{NotApproved, Refusal};
use crate::run_files::RunFolder;
use crate::{command_inputs, input_types, remote_commands};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use uuid::Uuid;

#[derive(Clone)]
pub struct Approval {
    pub expires: std::time::Instant,
    // The displayed outline omits host settings and per-step gates.
    steps_stamp: Option<blake3::Hash>,
    pub id: Uuid,
    pub peer: InstanceId,
    pub computer: String,
    pub project: ProjectId,
    pub name: String,
    pub command: Command,
    /// A step of another project says there which folder it runs in.
    pub chain: Option<Chain<Shown>>,
    /// What the chain is called that this is a step of, in its quotes and
    /// with its project where that isn't this one.
    pub step_of: Option<String>,
    pub folders: Vec<PathBuf>,
    pub supplied: Vec<Supplied>,
}

/// An input of the run, called as a run sheet calls it, and what the other
/// computer supplies for it. No `Debug`, which could end up in the log.
#[derive(Clone, PartialEq)]
pub struct Supplied {
    pub name: String,
    pub given: Given,
}

#[derive(Clone, PartialEq)]
pub enum Given {
    Value(String),
    Files(Vec<SuppliedFile>),
}

/// A file that came for a run, which is on this computer by now.
#[derive(Clone, PartialEq)]
pub struct SuppliedFile {
    pub name: String,
    pub size: u64,
    /// Where its copy is, until the run ends or is turned away.
    pub path: PathBuf,
}

impl std::fmt::Debug for Approval {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Approval")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Approval {
    /// Of a chain, `with_steps` says what it runs.
    pub fn new(peer: InstanceId, computer: &str, p: &Project, c: &Command) -> Self {
        Self {
            id: Uuid::new_v4(),
            expires: std::time::Instant::now() + crate::model::RemoteTimeout::default().duration(),
            steps_stamp: None,
            peer,
            computer: computer.into(),
            project: p.id,
            name: p.name.clone(),
            command: c.clone(),
            chain: None,
            step_of: None,
            folders: folders(p, c).cloned().collect(),
            supplied: vec![],
        }
    }

    /// `steps` are the ones that run, for a chain. One that is asked for
    /// without them is never approved: it isn't what `unchanged` finds.
    pub fn with_steps(mut self, steps: Option<&Chain<Ready>>) -> Self {
        (self.chain, self.steps_stamp) = outline(steps);
        self
    }

    /// Notes what the other computer sent for each input of the run:
    /// `values` and `files` by the keys of its inputs.
    pub(crate) fn supply(&mut self, values: &[(String, String)], files: Option<&RunFolder>) {
        let asked: Vec<_> = match &self.chain {
            Some(chain) => {
                let all = chain.inputs().into_iter();
                all.map(|i| (i.key(), i.name(), i.kind)).collect()
            }
            None => {
                let types = &self.command.input_types;
                let all = command_inputs::inputs(&self.command.line).into_iter();
                all.map(|i| {
                    let kind = input_types::type_of(types, &i.var);
                    (i.var, i.label, kind)
                })
                .collect()
            }
        };
        let supplied = asked.into_iter().map(|(key, name, kind)| {
            let given = match kind.files() {
                Some(_) => {
                    let sent = files.into_iter().flat_map(RunFolder::copies);
                    let mine = sent.filter(|(f, _)| f.var == key);
                    let mine = mine.map(|(f, path)| SuppliedFile {
                        name: f.name.clone(),
                        size: f.size,
                        path,
                    });
                    Given::Files(mine.collect())
                }
                None => {
                    let value = values.iter().find(|(var, _)| *var == key);
                    Given::Value(value.map(|(_, v)| v.clone()).unwrap_or_default())
                }
            };
            Supplied { name, given }
        });
        self.supplied = supplied.collect();
    }

    /// The files that came for all of its inputs.
    pub fn files(&self) -> impl Iterator<Item = &SuppliedFile> {
        self.supplied.iter().flat_map(|input| match &input.given {
            Given::Files(all) => all.as_slice(),
            Given::Value(_) => &[],
        })
    }

    pub(crate) fn unchanged(&self, p: &Project, c: &Command, steps: Option<&Chain<Ready>>) -> bool {
        if self.command != *c || self.name != p.name || self.project != p.id {
            return false;
        }
        let (chain, stamp) = outline(steps);
        self.folders.iter().eq(folders(p, c)) && self.chain == chain && self.steps_stamp == stamp
    }
}

fn folders<'a>(p: &'a Project, c: &Command) -> impl Iterator<Item = &'a PathBuf> + use<'a> {
    let all = remote_commands::builtin(c).is_some();
    // It works on none.
    let none = remote_commands::runs_app(c);
    p.folders
        .iter()
        .filter(move |f| !none && (all || f.id == p.primary))
        .filter_map(|f| f.local_path.as_ref())
}

fn outline(steps: Option<&Chain<Ready>>) -> (Option<Chain<Shown>>, Option<blake3::Hash>) {
    let Some(steps) = steps else {
        return (None, None);
    };
    // Bind the parts omitted from Shown. Running a step separately can
    // change its last-run hash without changing the reviewed chain.
    let mut hash = blake3::Hasher::new();
    for (_, step) in steps.numbered() {
        let (c, project) = (&step.command.command, step.command.project);
        let limits = (c.minimum_s, remote_commands::gated(c));
        serde_json::to_writer(
            &mut hash,
            &(project, step.command.primary, c.id, c.local(), limits),
        )
        .expect("command settings are plain data");
    }
    (Some(steps.shown()), Some(hash.finalize()))
}

struct Waiting {
    ui: StateHandle,
    id: Uuid,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.ui.update(|s| {
            s.approvals.retain(|a| a.id != self.id);
            s.decisions.remove(&self.id);
        });
    }
}

impl Core {
    pub(super) fn answer_run(&self, id: Uuid, allow: bool) {
        if let Some(reply) = self.ui.lock().decisions.remove(&id) {
            let _ = reply.send(allow);
        }
    }

    /// Waits for this computer's user to allow `request`, and returns what
    /// showed of its files as they did. A no, or no answer in time, is said
    /// here, whatever it was that asked.
    pub(super) async fn approve(&self, mut request: Arc<Approval>) -> Result<Seen, Refusal> {
        let me = self.shared.settings.read().await.clone();
        let limit = me.remote_timeout.duration();
        Arc::make_mut(&mut request).expires = std::time::Instant::now() + limit;
        let id = request.id;
        let (send, mut reply) = watch::channel(false);
        self.ui.update(|s| {
            if s.approvals.len() >= 8 {
                return Err(Refusal::same(
                    "Too many requests are awaiting approval. Try again later.",
                ));
            }
            s.approvals.push(request.clone());
            s.decisions.insert(id, send);
            Ok(())
        })?;
        let _waiting = Waiting {
            ui: self.ui.clone(),
            id,
        };
        self.alert(&me, Alert::Approval(request.peer));
        let mut check = tokio::time::interval(Duration::from_millis(500));
        let expired = tokio::time::sleep_until(request.expires.into());
        tokio::pin!(expired);
        loop {
            tokio::select! {
                biased;
                _ = &mut expired => {
                    self.ui.warn(format!(
                        "Turned away {}: it asked to run `{}`, and nobody here answered in time.",
                        request.computer, request.command.label
                    ));
                    return Err(Refusal::told(NotApproved::Unanswered.to_string()));
                }
                choice = reply.changed() => {
                    if choice.is_ok() && *reply.borrow() {
                        // Before its sheet closes, which drops them.
                        let previews = self.ui.lock().previews.clone();
                        let seen = |f: &SuppliedFile| {
                            Some((f.path.clone(), previews.read_of(&f.path)?))
                        };
                        return Ok(smaller(request.files().filter_map(seen).collect()).await);
                    }
                    self.ui.info(format!(
                        "Denied {}'s request to run `{}`.",
                        request.computer, request.command.label
                    ));
                    return Err(Refusal::told(NotApproved::Denied.to_string()));
                }
                _ = check.tick() => {
                    let all = self.shared.projects.read().await;
                    let live = all.iter().find(|p| p.id == request.project).is_some_and(|p| {
                        let c = p.commands.iter().find(|c| c.id == request.command.id);
                        c.is_some_and(|c| {
                            let steps = c.chain.as_ref().and_then(|s| s.filled(&all, p).ok());
                            request.unchanged(p, c, steps.as_ref())
                        })
                    });
                    if !live {return Err(changed());}
                }
            }
        }
    }
}

pub(super) fn changed() -> Refusal {
    Refusal::same(
        "The command, its permissions or its folder changed while awaiting approval. Review it and try again.",
    )
}
