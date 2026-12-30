//! Running a chain here because a paired computer asked. `remote_host` has
//! checked all of it and waited for its turn by then. What the chain says
//! of itself goes to that computer among what its commands print, and this
//! computer's user sees the run and can stop it, as with any command.

use super::chain_run::{Asking, ChainRun};
use super::history_files::Seen;
use super::remote_checks::{Allowed, Asker};
use super::remote_host::{LINES_AHEAD, files_said};
use super::run_clock::timed;
use super::state::{CommandRun, RunStatus};
use super::{Core, runs};
use crate::net::RemoteRun;
use crate::run_files::RunFolder;
use tokio_util::sync::CancellationToken;
use tracing::info;
use uuid::Uuid;

impl Core {
    /// Nothing here waits, so a chain that started is always listed. It
    /// runs with `approved` once this computer's user allowed it, which is
    /// what they saw of the files.
    pub(super) fn start_chain(
        &self,
        who: &Asker<'_>,
        job: Allowed,
        approved: Option<Seen>,
        inputs: &[(String, String)],
        files: Option<RunFolder>,
    ) -> RemoteRun {
        let Allowed {
            command,
            steps,
            project,
            ..
        } = job;
        let steps = steps.unwrap_or_default();
        let (id, label, name) = (command.id, command.label, project.name.clone());
        let stopped_here = CancellationToken::new();
        let held = self.runs.reserve(
            id,
            Some(runs::Asker {
                id: who.id,
                project: project.id,
                stopped_here: stopped_here.clone(),
            }),
        );
        // Hanging up stops it as Stop does.
        let stop = (*held.stop).clone().drop_guard();
        let asker = who.name.to_string();
        let shown = CommandRun::started(Some(asker.clone()));
        let clock = shown.clock.clone();
        self.ui.update(|s| {
            s.command_runs.insert(id, shown);
        });
        info!("running the chain `{label}` in `{name}` for {asker}");
        let with = files_said(who, files.as_ref());
        let (out, output) = tokio::sync::mpsc::channel(LINES_AHEAD);
        let run = ChainRun {
            args: steps.args(inputs, files.as_ref()),
            project,
            id,
            steps,
            asker: Some(Asking {
                approved: approved.is_some(),
                name: asker.clone(),
                id: who.id,
                out,
                _files: files,
                seen: approved.unwrap_or_default(),
            }),
            clock,
            entry: Uuid::new_v4(),
            files: Vec::new(),
        };
        let ui = self.ui.clone();
        self.run_steps(run, held, move |status, took| {
            let [within, after] = timed(took);
            match status {
                RunStatus::Exited(Some(0)) => ui.info(format!(
                    "{asker} ran the chain `{label}` in `{name}`{with}: it passed{within}."
                )),
                RunStatus::Exited(None) => ui.info(format!(
                    "The chain `{label}`, which {asker} ran in `{name}`, was stopped{after}."
                )),
                RunStatus::Failed(why) => ui.error(format!(
                    "The chain `{label}`, which {asker} ran in `{name}`, failed{after}: {why}"
                )),
                _ => ui.info(format!(
                    "{asker} ran the chain `{label}` in `{name}`{with}: it failed{after}, as a \
                     step didn't pass."
                )),
            }
        });
        RemoteRun {
            output,
            stop,
            stopped_here,
        }
    }
}
