//! One command of a chain, each time it runs: whether it is still what was
//! looked over, its files, its turn and its output.

use super::chain_run::{Asking, ChainRun};
use super::chain_steps::{Halt, Steps, Went};
use super::remote_host::LINES_AHEAD;
use super::run_files_here::with_files;
use super::state::RunStatus;
use crate::chain::{Args, Chain, member};
use crate::commands::{self, CommandOutput};
use crate::model::{Command, CommandId, Project};
use crate::{command_inputs, input_types, remote_commands, run_files};
use anyhow::{Context, anyhow};
use std::path::PathBuf;
use tokio::sync::{MutexGuard, mpsc, oneshot};

impl Steps<'_> {
    pub(super) async fn command(&self, c: &Command, args: &Args) -> Result<Went, Halt> {
        let status = self.ran(c, args).await?;
        if self.stop.is_cancelled() {
            return Err(Halt::Stopped);
        }
        let status = match status {
            // Not by stopping the chain: something else ended it.
            RunStatus::Exited(None) => RunStatus::Failed(format!("`{}` was interrupted.", c.label)),
            status => status,
        };
        let passed = status == RunStatus::Exited(Some(0));
        let said = match &status {
            RunStatus::Failed(why) => why.clone(),
            RunStatus::Exited(Some(0)) => format!("{} passed.", c.label),
            RunStatus::Exited(Some(code)) => format!("{} failed with exit code {code}.", c.label),
            _ => return Err(anyhow!("Lost track of `{}`.", c.label).into()),
        };
        self.say(said, !passed).await;
        Ok((!passed).then_some(status))
    }

    /// Runs `c` once. A step that can't start has failed, which the steps
    /// after it can put right; a chain that changed goes no further.
    async fn ran(&self, c: &Command, args: &Args) -> Result<RunStatus, Halt> {
        let failed = |why: String| Ok(RunStatus::Failed(why));
        let label = &c.label;
        let folder = match run_files::file_inputs(&c.line, &c.input_types).is_empty() {
            true => None,
            false => match self.files(c, args).await {
                Ok(folder) => folder,
                Err(why) => return failed(format!("{why:#}")),
            },
        };
        if let Some(who) = &self.run.asker
            && !who.approved
            && remote_commands::gated(c)
        {
            // Without a chain decision, each gated attempt still needs one.
            let p = &self.run.project;
            self.still(&self.core.shared.projects.read().await)?;
            let mut request = super::Approval::new(who.id, &who.name, p, c);
            request.step_of = p
                .commands
                .iter()
                .find(|t| t.id == self.run.id)
                .map(|t| t.label.clone());
            request.inputs = args.values.clone();
            request.files = args
                .files
                .iter()
                .flat_map(|(_, files)| files.iter())
                .filter_map(|f| f.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .collect();
            tokio::select! {
                () = self.stop.cancelled() => return Err(Halt::Stopped),
                choice = self.core.approve(request.into()) => choice.map_err(|r| anyhow!(r.theirs))?,
            }
        }
        let Some(starting) = self.turn(c).await? else {
            return failed(format!("`{label}` is running already."));
        };
        let all = self.core.shared.projects.read().await;
        let cwd = self.still(&all)?;
        let values = match &folder {
            Some(folder) => with_files(&args.values, folder),
            None => args.values.clone(),
        };
        let env = match command_inputs::values_for(&c.line, &values) {
            Ok(env) => env,
            Err(i) => return failed(format!("`{label}` needs a value for {}.", i.label)),
        };
        if let Some(why) = input_types::refusal(&c.input_types, &c.line, &env, Some(&cwd)) {
            return failed(format!("`{label}` did not run: {why}"));
        }
        if self.stop.is_cancelled() {
            return Err(Halt::Stopped);
        }
        let (tx, rx) = std::sync::mpsc::sync_channel(LINES_AHEAD);
        let env = c.environment(env);
        let running =
            match commands::run_with_input(&c.line, &cwd, &env, tx, self.run.asker.is_none()) {
                Ok(running) => running,
                Err(e) => return failed(format!("`{label}` could not start: {e:#}")),
            };
        let running = self.core.runs.add(c.id, running, None, folder);
        drop((all, starting));
        let (send, mut ended) = oneshot::channel();
        let mut asker = Pieces::to(self.run.asker.as_ref().map(|a| a.out.clone()));
        self.core.follow_into(
            c.id,
            self.run.id,
            rx,
            move |out| asker.pass(out),
            move |_, status| {
                let _ = send.send(status.clone());
            },
        );
        let status = tokio::select! {
            status = &mut ended => status,
            () = self.stop.cancelled() => {
                running.stop();
                ended.await
            }
        };
        Ok(status.context("Lost track of how the step ended.")?)
    }

    async fn files(
        &self,
        c: &Command,
        args: &Args,
    ) -> anyhow::Result<Option<run_files::RunFolder>> {
        let files = self
            .core
            .files_here(self.run.id, c, &args.files, self.stop)
            .await;
        self.core.ui.update(|s| {
            if let Some(r) = s.command_runs.get_mut(&self.run.id) {
                r.sending = None;
            }
        });
        files
    }

    /// Keeps every other run from starting, once none of `c` is under way.
    /// For a paired computer a step waits its turn, as a command does. This
    /// computer's user sees that it is busy, and gets None.
    async fn turn(&self, c: &Command) -> Result<Option<MutexGuard<'_, ()>>, Halt> {
        let mut said = false;
        loop {
            // Listening before looking, so a run that ends in between
            // isn't missed.
            let ended = self.core.runs.ended.notified();
            tokio::pin!(ended);
            ended.as_mut().enable();
            let starting = self.core.runs.starting.lock().await;
            if !self.core.runs.running(c.id) {
                return Ok(Some(starting));
            }
            drop(starting);
            if self.run.asker.is_none() {
                return Ok(None);
            }
            if !std::mem::replace(&mut said, true) {
                self.say(
                    format!("Waiting for another run of {} to end.", c.label),
                    false,
                )
                .await;
            }
            tokio::select! {
                () = ended => {}
                () = self.stop.cancelled() => return Err(Halt::Stopped),
            }
        }
    }

    /// Even an unchanged step may do work that relies on a later one.
    /// Check the entire review before each start, including retries.
    fn still(&self, all: &[Project]) -> anyhow::Result<PathBuf> {
        let ChainRun { project, id, .. } = self.run;
        let p = all
            .iter()
            .find(|p| p.id == project.id)
            .context("The project was removed, so the rest of the chain did not run.")?;
        let unchanged = |c: &Command| {
            member(p, c.id).is_some_and(|now| {
                (self.run.asker.is_none()
                    || remote_commands::gated(now) == remote_commands::gated(c))
                    && now.label == c.label
                    && now.local() == c.local()
                    && now.line == c.line
                    && now.description == c.description
                    && now.input_types == c.input_types
                    && now.created_on == c.created_on
            })
        };
        let theirs = |asker: &Asking| {
            let chain = p.commands.iter().find(|c| c.id == *id);
            let saved = project.commands.iter().find(|c| c.id == *id);
            chain.zip(saved).is_some_and(|(chain, saved)| {
                remote_commands::allowed(p, chain, asker.id)
                    && remote_commands::gated(chain) == remote_commands::gated(saved)
            })
        };
        let same = steps(p, *id) == steps(project, *id)
            && p.primary == project.primary
            && primary(p) == primary(project)
            && self
                .run
                .steps
                .numbered()
                .iter()
                .all(|(_, step)| unchanged(&step.command))
            && self.run.asker.as_ref().is_none_or(theirs);
        primary(p).filter(|_| same).ok_or_else(|| {
            anyhow!(
                "The chain, its folder or one of its commands changed while it ran, so the rest \
                 of it did not run. Look it over before you run it again."
            )
        })
    }
}

fn steps(p: &Project, id: CommandId) -> Option<&Chain> {
    let c = p.commands.iter().find(|c| c.id == id && !c.deleted)?;
    c.chain.as_ref()
}

fn primary(p: &Project) -> Option<PathBuf> {
    let primary = p.folders.iter().find(|f| f.id == p.primary)?;
    primary.local_path.clone()
}

/// Passes what a step prints on to the computer that asked for the chain.
/// A step can end in the middle of a line, and what comes next, of the
/// chain or of another step, starts a line of its own: so a piece without a
/// line end is kept until it is known whether more of its line follows.
struct Pieces {
    to: Option<mpsc::Sender<CommandOutput>>,
    /// Kept from the output, and from the error output.
    kept: [Option<String>; 2],
}

impl Pieces {
    fn to(to: Option<mpsc::Sender<CommandOutput>>) -> Pieces {
        Pieces {
            to,
            kept: [None, None],
        }
    }

    fn pass(&mut self, out: &CommandOutput) {
        let Some(to) = &self.to else { return };
        // An asker that left is no reason to stop reading: the chain is
        // being stopped, and this computer still shows it.
        let put = |stderr, text, open| {
            let _ = to.blocking_send(CommandOutput::Line { stderr, text, open });
        };
        match out {
            CommandOutput::Line { stderr, text, open } => {
                let kept = &mut self.kept[usize::from(*stderr)];
                if let Some(before) = kept.take() {
                    put(*stderr, before, true);
                }
                match open {
                    true => *kept = Some(text.clone()),
                    false => put(*stderr, text.clone(), false),
                }
            }
            _ => {
                for (stderr, kept) in [false, true].into_iter().zip(&mut self.kept) {
                    if let Some(last) = kept.take() {
                        put(stderr, last, false);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, open: bool) -> CommandOutput {
        CommandOutput::Line {
            stderr: false,
            text: text.into(),
            open,
        }
    }

    #[test]
    fn a_step_that_ends_in_the_middle_of_a_line_has_it_ended() {
        let (tx, mut rx) = mpsc::channel(8);
        let mut pieces = Pieces::to(Some(tx));
        let all = [line("one", false), line("tw", true), line("o", true)];
        all.iter().for_each(|out| pieces.pass(out));
        pieces.pass(&CommandOutput::Exited(Some(0)));
        drop(pieces);
        let mut passed = Vec::new();
        while let Ok(out) = rx.try_recv() {
            passed.push(out);
        }
        assert_eq!(
            passed,
            [line("one", false), line("tw", true), line("o", false)]
        );
    }
}
