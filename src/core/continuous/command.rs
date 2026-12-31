//! The two commands that a continuous push and a continuous pull are in a
//! project's list (`remote_commands::Continuous`): adding one, changing it
//! and running it.

use super::facts::What;
use super::report::Report;
use super::session::Session;
use crate::core::projects::project;
use crate::core::{CommandRun, Core, PastRun};
use crate::model::{Command, CommandId, ProjectId, groups::Row};
use crate::remote_commands::Continuous;
use crate::transfer::continuous::Order;
use crate::transfer::projects::now_ms;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use uuid::Uuid;

impl Core {
    /// Adds the command, or changes the one that is `editing`. A project has
    /// at most one for each computer and direction.
    pub(in crate::core) async fn continuous_command(
        &self,
        id: ProjectId,
        editing: Option<CommandId>,
        set: Continuous,
        description: &str,
    ) -> anyhow::Result<()> {
        let with = set.with.unwrap_or_default();
        let paired = self.paired_among(&[with]).await;
        self.edit_commands(|all, _| {
            let Some((_, name)) = paired.first() else {
                return Err("Choose a paired computer for it to work with.".into());
            };
            let p = project(all, id)?;
            let label = set.label();
            let same = |c: &&mut Command| {
                let of = Continuous::of(c).filter(|_| !c.deleted);
                of.is_some_and(|o| (o.direction, o.with) == (set.direction, set.with))
            };
            if let Some(other) = p.commands.iter_mut().find(same)
                && Some(other.id) != editing
            {
                return Err(format!(
                    "This project already has a {label} for {name}. Choose Edit on its row."
                ));
            }
            let description = description.trim().chars();
            let most = crate::command_text::MAX_COMMAND_DESCRIPTION_CHARS;
            let description: String = description.take(most).collect();
            let c = match editing {
                None => {
                    p.commands.push(set.command(now_ms()));
                    p.commands.last_mut()
                }
                Some(id) => p.commands.iter_mut().find(|c| c.id == id && !c.deleted),
            };
            let c = c.filter(|c| Continuous::of(c).is_some_and(|o| o.kind() == set.kind()));
            let c = c.ok_or_else(|| format!("{label} was deleted. Add it again."))?;
            set.set(c);
            c.description = description;
            Ok(format!("Saved {label} for {name} in {}.", p.name))
        })
        .await
    }

    /// Starts it. It goes on until it is stopped, which `runs` does.
    pub(in crate::core) async fn run_continuous(
        &self,
        project: ProjectId,
        command: CommandId,
    ) -> anyhow::Result<()> {
        // The projects as saved, whatever the window drew.
        let set = {
            let all = self.shared.projects.read().await;
            let p = all.iter().find(|p| p.id == project);
            let c = p.and_then(|p| p.commands.iter().find(|c| c.id == command && !c.deleted));
            c.and_then(Continuous::of)
        };
        let set = set.ok_or_else(|| anyhow::anyhow!("That command no longer exists."))?;
        let nobody = || {
            let label = set.label();
            anyhow::anyhow!("{label} has no computer to work with. Choose Edit on its row.")
        };
        let peer = set.with.ok_or_else(nobody)?;
        let what = What {
            command,
            project,
            peer,
            direction: set.direction,
        };
        let facts = self.facts(&what).await.map_err(anyhow::Error::msg)?;
        let _starting = self.shared.starts.gate.lock().await;
        if self.runs.running(command) {
            anyhow::bail!("{} is on already.", set.label());
        }
        let run = self.runs.reserve(command, None);
        let shown = CommandRun::started(None);
        let past = PastRun::new(project, Row::Here(command), "You".into());
        let record = past.track(&self.ui, &shown.clock);
        let id = Uuid::new_v4();
        let report = Report::new(id, what, self.ui.clone(), record, shown);
        let order = Order {
            id,
            peer,
            project,
            direction: set.direction,
            spare: Default::default(),
            told: false,
            began: false,
            reads: Default::default(),
        };
        self.continuous.on.fetch_add(1, Ordering::Relaxed);
        let session = Session::new(self.clone(), facts, order, report);
        tokio::spawn(session.run(run));
        Ok(())
    }

    /// Projects, computers or settings changed: what is on may have to go on
    /// otherwise or end, here and for other computers.
    pub(in crate::core) fn look_again(&self) {
        self.continuous.look_again();
        self.shared.continuous.look_again();
    }

    /// The app is on its way out, and each ends as its run is stopped. What
    /// this returns waits until the other computers heard of it, or for as
    /// long as the app stays for that.
    pub(in crate::core) fn end_continuous(&self) -> impl FnOnce() + '_ {
        self.continuous.closing.store(true, Ordering::Relaxed);
        let theirs = self.shared.continuous.close();
        move || {
            let until = Instant::now() + self.continuous.pace.goodbye;
            let waits = || {
                self.continuous.on.load(Ordering::Relaxed) > 0
                    || theirs && !self.shared.continuous.quiet()
            };
            while waits() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}
