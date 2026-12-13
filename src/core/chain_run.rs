//! Run a reviewed chain on this computer. A chain owns one cancellable
//! slot for its lifetime and claims each member only while it uses it.
use super::Core;
use super::commands::{live_command, new_command};
use super::projects::{project, required};
use super::run_files_here::with_files;
use super::state::{CommandRun, OutputLine, RunStatus};
use crate::chain::{Args, Chain, member};
use crate::command_text::CommandText;
use crate::model::{Command, CommandId, Os, Project, ProjectId};
use crate::shared_commands::stamp_after;
use crate::transfer::projects::now_ms;
use crate::{command_inputs, commands, input_types, run_files};
use anyhow::{Context, bail};
use tokio_util::sync::CancellationToken;

impl Core {
    pub(super) async fn save_chain(
        &self,
        pid: ProjectId,
        id: Option<CommandId>,
        name: String,
        mut chain: Chain,
    ) -> anyhow::Result<()> {
        self.edit_commands(|all, _| {
            let p = project(all, pid)?;
            let name = required(&name, "Give this chain a name.")?;
            chain.check(p)?;
            for group in &mut chain.groups {
                group.name = group.name.trim().to_string();
                group.steps[0].when = Default::default();
            }
            chain.groups[0].when = Default::default();
            if let Some(id) = id {
                let c = live_command(p, id)?;
                if c.chain.is_none() {
                    return Err("This command is no longer a chain.".into());
                }
                c.label = name.clone();
                c.chain = Some(chain);
                c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms());
            } else {
                let mut c =
                    new_command(&CommandText::new(&name, ""), Os::current(), now_ms(), None);
                c.chain = Some(chain);
                p.commands.push(c);
            }
            Ok(format!("Saved chain `{name}` in `{}`.", p.name))
        })
        .await
    }

    pub(super) async fn run_chain(
        &self,
        project: ProjectId,
        id: CommandId,
        hash: String,
        args: Vec<Args>,
    ) -> anyhow::Result<()> {
        let _start = self.runs.starting.lock().await;
        if self.runs.running(id) {
            bail!("This chain is running. Stop it first.");
        }
        let all = self.shared.projects.read().await;
        let p = all
            .iter()
            .find(|p| p.id == project)
            .context("This project was removed.")?;
        let c = p
            .commands
            .iter()
            .find(|c| c.id == id && !c.deleted)
            .context("The chain was removed.")?;
        let chain = c
            .chain
            .as_ref()
            .context("This command is no longer a chain.")?;
        if chain.review(p).map_err(anyhow::Error::msg)? != hash || chain.len_steps() != args.len() {
            bail!("The chain changed. Review its steps and run it again.");
        }
        let plan = Plan {
            project: p.clone(),
            id,
        };
        let label = c.label.clone();
        let chain = chain.clone();
        drop(all);
        let reservation = self.runs.copying(id);
        self.ui.update(|s| {
            s.command_runs.insert(id, CommandRun::started(None));
        });
        self.ui.info(format!("Started chain `{label}`."));
        let core = self.clone();
        tokio::spawn(async move {
            let status = plan.run(&core, &chain, args, &reservation.stop).await;
            let status = match status {
                _ if reservation.stop.is_cancelled() => RunStatus::Exited(None),
                Ok(status) => status,
                Err(e) => RunStatus::Failed(format!("{e:#}")),
            };
            let note = match &status {
                RunStatus::Exited(Some(0)) => "finished successfully".to_string(),
                RunStatus::Exited(None) => "was stopped".into(),
                RunStatus::Failed(why) => format!("stopped. {why}"),
                _ => "finished with failed steps".into(),
            };
            core.ui.update(|s| {
                if let Some(r) = s.command_runs.get_mut(&id) {
                    r.status = status;
                    r.sending = None;
                }
            });
            core.ui.info(format!("Chain `{label}` {note}."));
            drop(reservation);
        });
        Ok(())
    }
}

struct Plan {
    project: Project,
    id: CommandId,
}

impl Plan {
    fn line(&self, core: &Core, text: String, stderr: bool) {
        core.ui.update(|s| {
            if let Some(r) = s.command_runs.get_mut(&self.id) {
                r.push(OutputLine { stderr, text });
            }
        });
    }

    async fn run(
        &self,
        core: &Core,
        chain: &Chain,
        args: Vec<Args>,
        stop: &CancellationToken,
    ) -> anyhow::Result<RunStatus> {
        let mut inputs = args.into_iter();
        let mut previous_group = None;
        let mut failure = None;
        for (i, group) in chain.groups.iter().enumerate() {
            if stop.is_cancelled() {
                return Ok(RunStatus::Exited(None));
            }
            if !group.when.allows(previous_group, failure.is_none()) {
                self.line(
                    core,
                    format!("Skipped group {} · {}", i + 1, group.name),
                    false,
                );
                inputs.by_ref().take(group.steps.len()).for_each(drop);
                continue;
            }
            self.line(core, format!("Group {} · {}", i + 1, group.name), false);
            let mut previous = None;
            let mut passed = true;
            for (j, step) in group.steps.iter().enumerate() {
                if stop.is_cancelled() {
                    return Ok(RunStatus::Exited(None));
                }
                let args = inputs.next().expect("validated step count");
                let c = member(&self.project, step.command).expect("reviewed step");
                let title = format!("{}.{}  {}", i + 1, j + 1, c.label);
                if !step.when.allows(previous, passed) {
                    self.line(
                        core,
                        format!("Skipped {title} · {}", step.when.label()),
                        false,
                    );
                    continue;
                }
                self.line(core, title, false);
                let status = self.step(core, c, args, stop).await?;
                if stop.is_cancelled() {
                    return Ok(RunStatus::Exited(None));
                }
                let status = match status {
                    RunStatus::Exited(None) => {
                        RunStatus::Failed(format!("{} was interrupted.", c.label))
                    }
                    status => status,
                };
                let ok = status == RunStatus::Exited(Some(0));
                previous = Some(ok);
                passed &= ok;
                let note = match &status {
                    RunStatus::Exited(Some(code)) => format!("{} exited with {code}", c.label),
                    RunStatus::Failed(e) => format!("{} failed. {e}", c.label),
                    _ => format!("{} was interrupted", c.label),
                };
                self.line(core, note, !ok);
                if !ok {
                    failure.get_or_insert(status);
                }
            }
            previous_group = Some(passed);
        }
        Ok(failure.unwrap_or(RunStatus::Exited(Some(0))))
    }

    async fn step(
        &self,
        core: &Core,
        c: &Command,
        args: Args,
        stop: &CancellationToken,
    ) -> anyhow::Result<RunStatus> {
        let folder = if run_files::file_inputs(&c.line, &c.input_types).is_empty() {
            None
        } else {
            let files = core.files_here(self.id, c, &args.files, stop).await;
            core.ui.update(|s| {
                if let Some(r) = s.command_runs.get_mut(&self.id) {
                    r.sending = None;
                }
            });
            match files {
                Ok(folder) => folder,
                Err(e) => return Ok(RunStatus::Failed(format!("{e:#}"))),
            }
        };
        let starting = core.runs.starting.lock().await;
        let all = core.shared.projects.read().await;
        let p = all
            .iter()
            .find(|p| p.id == self.project.id)
            .context("Project removed. The remaining steps were cancelled.")?;
        let primary = |p: &Project| {
            p.folders
                .iter()
                .find(|f| f.id == p.primary)
                .and_then(|f| f.local_path.clone())
        };
        let cwd = primary(p).context("Choose a primary folder before running this chain.")?;
        fn chain(p: &Project, id: CommandId) -> Option<&Chain> {
            p.commands
                .iter()
                .find(|x| x.id == id && !x.deleted)
                .and_then(|x| x.chain.as_ref())
        }
        let same = member(p, c.id)
            .is_some_and(|now| now.text() == c.text() && now.created_on == c.created_on);
        if !same
            || chain(p, self.id) != chain(&self.project, self.id)
            || Some(&cwd) != primary(&self.project).as_ref()
            || p.primary != self.project.primary
        {
            bail!(
                "The chain, its folder or `{}` changed. Review it before running again.",
                c.label
            );
        }
        // An invalidated review aborts everything. A step that failed
        // to start still has an outcome for cleanup and recovery steps.
        if core.runs.running(c.id) {
            return Ok(RunStatus::Failed(format!(
                "`{}` is already running.",
                c.label
            )));
        }
        let values = match &folder {
            Some(f) => with_files(&args.values, f),
            None => args.values,
        };
        let env = match command_inputs::values_for(&c.line, &values) {
            Ok(env) => env,
            Err(i) => {
                return Ok(RunStatus::Failed(format!(
                    "{} needs a value for {}.",
                    c.label, i.label
                )));
            }
        };
        if let Some(why) = input_types::refusal(&c.input_types, &c.line, &env, Some(&cwd)) {
            return Ok(RunStatus::Failed(format!(
                "{} could not run. {why}",
                c.label
            )));
        }
        if stop.is_cancelled() {
            return Ok(RunStatus::Exited(None));
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let run = match commands::run(&c.line, &cwd, &env, tx) {
            Ok(run) => run,
            Err(e) => {
                return Ok(RunStatus::Failed(format!(
                    "Could not start `{}`. {e:#}",
                    c.label
                )));
            }
        };
        let running = core.runs.add(c.id, run, None, folder);
        drop(all);
        drop(starting);
        let (send, mut ended) = tokio::sync::oneshot::channel();
        core.follow_into(
            c.id,
            self.id,
            rx,
            |_| {},
            move |_, status| {
                let _ = send.send(status.clone());
            },
        );
        let result = tokio::select! {
            r=&mut ended=>r,
            _=stop.cancelled()=>{running.stop(); ended.await}
        };
        result.context("Lost the step's exit status.")
    }
}
