//! One command of a chain, each time it runs: whether it is still what was
//! looked over, its files, its turn and its output.

use super::RunClock;
use super::chain_pieces::Pieces;
use super::chain_steps::{Halt, Steps, Turn, Went};
use super::history_files::of_step;
use super::run_files_here::with_files;
use super::runs::Shown;
use super::state::RunStatus;
use crate::chain::{Args, CHAIN_FOLDER, runs_in};
use crate::commands::{self, for_asker};
use crate::model::Command;
use crate::net::{refused, why_not};
use crate::protocol::StepRun;
use crate::{command_inputs, input_types, remote_commands, run_files, units};
use anyhow::{Context, anyhow};
use tokio::sync::{MutexGuard, oneshot};

impl Steps<'_> {
    pub(super) async fn command(&self, turn: Turn<'_>) -> Result<Went, Halt> {
        let (label, nth) = (&turn.step.command.label, self.count(turn.at));
        let clock = RunClock::default();
        let status = self.ran(&turn, &clock).await?;
        let (stopped, took) = (self.stop.is_cancelled(), clock.read());
        if stopped && took.is_none() {
            return Err(Halt::Stopped);
        }
        let after = took.map(units::run_time).unwrap_or_default();
        let said = match &status {
            RunStatus::Exited(Some(0)) => format!("{label} passed in {after}."),
            // Of the app's own steps none has a program to give a code.
            RunStatus::Exited(Some(_)) if turn.step.built_in.is_some() => {
                format!("{label} failed after {after}.")
            }
            RunStatus::Exited(Some(code)) => {
                format!("{label} failed with exit code {code} after {after}.")
            }
            RunStatus::Exited(None) if stopped => format!("{label} was stopped after {after}."),
            // Not by stopping the chain: something else ended it.
            RunStatus::Exited(None) => format!("`{label}` was interrupted after {after}."),
            RunStatus::Failed(why) => why.clone(),
            RunStatus::Running => return Err(anyhow!("Lost track of `{label}`.").into()),
        };
        let exit_code = match status {
            RunStatus::Exited(code) => code,
            _ => None,
        };
        let run = StepRun {
            step: turn.number.into(),
            run: label.clone(),
            project: turn.step.from.clone(),
            nth,
            exit_code,
            duration_ms: took.map(units::millis),
        };
        let wrong = exit_code != Some(0) && !stopped;
        self.say_went(said.clone(), wrong, run).await;
        if stopped {
            return Err(Halt::Stopped);
        }
        Ok(match status {
            RunStatus::Exited(Some(0)) => None,
            RunStatus::Exited(None) => Some(RunStatus::Failed(said)),
            status => Some(status),
        })
    }

    /// Runs the step once, with `clock` counting how long that takes. One
    /// that can't start has failed, which the steps after it can put right;
    /// a chain that changed goes no further.
    async fn ran(&self, turn: &Turn<'_>, clock: &RunClock) -> Result<RunStatus, Halt> {
        if let Some(b) = &turn.step.built_in {
            return self.built_in(b, turn, clock).await;
        }
        let (c, args) = (&turn.step.command, &self.run.args[turn.at]);
        // Its own project's, whose folder, rate limit and history it is.
        let project = turn.step.project;
        let failed = |why: String| Ok(RunStatus::Failed(why));
        let (label, title) = (&c.label, turn.step.title());
        // What it waits for until it starts is no time of the chain's.
        let held = self.run.clock.hold();
        // A refusal stops the chain. It must not count as a failed run
        // that triggers a fallback or a fresh round of retries.
        let starts = &self.core.shared.starts;
        let check = || starts.check(project, c).map_err(anyhow::Error::msg);
        check()?;
        let mut waited = false;
        let folder = match run_files::file_inputs(&c.line, &c.input_types).is_empty() {
            true => None,
            false => {
                waited = true;
                let copying = format!("Copying files for {} {title}", turn.number);
                self.now(copying).await;
                match self.files(c, args).await {
                    Ok(folder) => folder,
                    Err(why) => return failed(format!("{why:#}")),
                }
            }
        };
        if let Some(who) = &self.run.asker
            && !who.approved
            && remote_commands::gated(c)
        {
            // Without a chain decision, each gated attempt still needs one.
            let mut request = {
                let all = self.core.shared.projects.read().await;
                self.still(&all, turn.step)?;
                let of = all.iter().find(|p| p.id == project);
                let of = of.context("The step's project was removed.")?;
                super::Approval::new(who.id, &who.name, of, c)
            };
            request.step_of = Some(self.run.named_from(project));
            request.supply(&args.values, folder.as_ref());
            waited = true;
            let asking = format!("Waiting for approval to run {} {title}", turn.number);
            self.now(asking).await;
            let choice = tokio::select! {
                () = self.stop.cancelled() => return Err(Halt::Stopped),
                choice = self.core.approve(request.into()) => choice,
            };
            if let Err(refusal) = choice {
                // Whoever asked reads it in what the chain printed.
                let me = self.core.shared.settings.read().await.name.clone();
                return Err(anyhow!(why_not(&refused(refusal.theirs), &me)).into());
            }
        }
        let Some(starting) = self.turn(c, &mut waited).await? else {
            return failed(format!("`{label}` is running already."));
        };
        let all = self.core.shared.projects.read().await;
        let cwd = self.still(&all, turn.step)?;
        check()?;
        let values = match &folder {
            Some(folder) => with_files(&args.values, folder),
            None => args.values.clone(),
        };
        let env = match command_inputs::values_for(&c.line, &values) {
            Ok(env) => env,
            Err(i) => return failed(format!("`{label}` needs a value for {}.", i.label)),
        };
        // What another computer chose is held to what this system hands
        // a program whole, as for a command it runs by itself.
        let afar = match &self.run.asker {
            Some(_) => input_types::from_afar(&c.input_types, &c.line, &args.values, Some(&cwd)),
            None => None,
        };
        let unfit = || input_types::refusal(&c.input_types, &c.line, &env, Some(&cwd));
        if let Some(why) = afar.or_else(unfit) {
            return failed(format!("`{label}` did not run: {why}"));
        }
        if self.stop.is_cancelled() {
            return Err(Halt::Stopped);
        }
        let (tx, rx) = commands::ahead();
        let files = folder.as_ref().map(|f| of_step(self.run, turn.number, f));
        let record = super::PastRun::here(
            project,
            c.id,
            self.run.step_source(project),
            &env,
            folder.as_ref(),
        )
        .with_files(files.unwrap_or_default());
        let mut env = self.core.environment(c, env);
        // `still` has just held it to where the chain's project is now.
        let home = runs_in(&self.run.project).map(|home| home.display().to_string());
        env.extend(home.map(|home| (CHAIN_FOLDER.to_string(), home)));
        let local = self.run.asker.is_none();
        let running = match self.core.launch(c, &cwd, &env, tx, local) {
            Ok(running) => running,
            Err(e) => {
                let why = match self.run.asker {
                    Some(_) => for_asker(&e),
                    None => format!("{e:#}"),
                };
                return failed(format!("`{label}` could not start: {why}"));
            }
        };
        held.until(running.started);
        let record = record.track(&self.core.ui, clock);
        let running = self.core.add_run(project, c.id, running, None, folder);
        drop((all, starting));
        if waited {
            self.now(turn.running.clone()).await;
        }
        let (send, mut ended) = oneshot::channel();
        let mut asker = Pieces::to(self.run.asker.as_ref().map(|a| a.out.clone()));
        let shown = Shown {
            cmd: c.id,
            record,
            chain: Some((self.run.id, self.run.entry)),
        };
        self.core.follow(
            shown,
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
    /// computer's user sees that it is busy, and gets None. `waited` is set
    /// once the chain says that it waits.
    async fn turn(
        &self,
        c: &Command,
        waited: &mut bool,
    ) -> Result<Option<MutexGuard<'_, ()>>, Halt> {
        let mut said = false;
        loop {
            // Listening before looking, so a run that ends in between
            // isn't missed.
            let ended = self.core.runs.ended.notified();
            tokio::pin!(ended);
            ended.as_mut().enable();
            let starting = self.core.shared.starts.gate.lock().await;
            if !self.core.runs.running(c.id) {
                return Ok(Some(starting));
            }
            drop(starting);
            if self.run.asker.is_none() {
                return Ok(None);
            }
            if !std::mem::replace(&mut said, true) {
                *waited = true;
                let waiting = format!("Waiting for another run of {} to end", c.label);
                self.now(waiting.clone()).await;
                self.say(waiting + ".", false).await;
            }
            tokio::select! {
                () = ended => {}
                () = self.stop.cancelled() => return Err(Halt::Stopped),
            }
        }
    }
}
