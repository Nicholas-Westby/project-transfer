//! The steps of a chain as they run: which come next, how often, and what
//! is said of each in the chain's output.

use super::Core;
use super::chain_run::ChainRun;
use super::state::{OutputLine, RunStatus};
use crate::chain::{Before, Item, Repeat, Until, capital, number, seconds};
use crate::commands::CommandOutput;
use crate::model::Command;
use std::pin::Pin;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// How a step went: None when it passed, or else what failed first in it.
pub(super) type Went = Option<RunStatus>;

/// Why a chain ends before its steps do.
pub(super) enum Halt {
    Stopped,
    /// It is no longer the chain that was looked over.
    Broken(anyhow::Error),
}

impl From<anyhow::Error> for Halt {
    fn from(e: anyhow::Error) -> Halt {
        Halt::Broken(e)
    }
}

pub(super) struct Steps<'a> {
    pub(super) core: &'a Core,
    pub(super) run: &'a ChainRun,
    pub(super) stop: &'a CancellationToken,
}

/// The group whose steps run.
#[derive(Clone, Default)]
struct Within {
    /// Its number, or "" for the chain itself.
    number: String,
    /// Which time it is for it and each group around it that repeats.
    times: String,
}

impl Steps<'_> {
    pub(super) async fn run(&self) -> Result<Went, Halt> {
        self.list(&self.run.steps.steps, Within::default(), 0).await
    }

    /// `first` is how many commands stand in the chain before `items`.
    fn list<'a>(
        &'a self,
        items: &'a [Item<Command>],
        within: Within,
        first: usize,
    ) -> Pin<Box<dyn Future<Output = Result<Went, Halt>> + Send + 'a>> {
        Box::pin(async move {
            let (mut last, mut failed, mut at) = (None, None, first);
            for (n, item) in items.iter().enumerate() {
                let number = number(&within.number, n);
                let title = title(item, &number);
                if item.when().allows(last, failed.is_none()) {
                    let went = self.step(item, &number, &title, &within, at).await?;
                    last = Some(went.is_none());
                    failed = failed.or(went);
                } else {
                    let in_group = !within.number.is_empty();
                    let when = item.when().said(Before::of(&items[..n]), in_group);
                    let when = when.replacen("If", "if", 1);
                    self.say(format!("Skipped {title}: it runs only {when}."), false)
                        .await;
                }
                at += item.commands();
            }
            Ok(failed)
        })
    }

    /// Runs `item` as often as it repeats.
    async fn step(
        &self,
        item: &Item<Command>,
        number: &str,
        title: &str,
        within: &Within,
        at: usize,
    ) -> Result<Went, Halt> {
        let Some(repeat) = item.repeat() else {
            return self.once(item, number, title, "", within, at).await;
        };
        let mut failed = None;
        for n in 1..=repeat.times {
            let pass = repeat.pass(n);
            let went = self.once(item, number, title, &pass, within, at).await?;
            let done = match repeat.until {
                Until::Passes => went.is_none(),
                Until::Fails => went.is_some(),
                Until::Count => false,
            };
            failed = match repeat.until {
                Until::Count => failed.or(went),
                _ => went,
            };
            if done {
                return Ok(failed);
            }
            if n < repeat.times {
                self.pause(repeat, title, within).await?;
            }
        }
        let tries = match repeat.until {
            Until::Passes => "didn't pass",
            Until::Fails => "didn't fail",
            Until::Count => return Ok(failed),
        };
        let text = format!("{} {tries} in {} tries.", capital(title), repeat.times);
        self.say(text, failed.is_some()).await;
        Ok(failed)
    }

    /// Runs `item` one time, which `pass` says is the how manieth when it
    /// repeats.
    async fn once(
        &self,
        item: &Item<Command>,
        number: &str,
        title: &str,
        pass: &str,
        within: &Within,
        at: usize,
    ) -> Result<Went, Halt> {
        if self.stop.is_cancelled() {
            return Err(Halt::Stopped);
        }
        let heading = match pass {
            "" => capital(title),
            _ => format!("{} · {pass}", capital(title)),
        };
        match item {
            Item::Group(g) => {
                self.say(heading, false).await;
                let times = match pass {
                    "" => within.times.clone(),
                    _ => format!("{} · group {number}: {pass}", within.times),
                };
                let number = number.to_string();
                self.list(&g.steps, Within { number, times }, at).await
            }
            Item::Step(s) => {
                self.now(format!("Running {heading}{}", within.times)).await;
                self.say(heading, false).await;
                self.command(&s.command, &self.run.args[at]).await
            }
        }
    }

    /// Waits out the time between two runs of a step.
    async fn pause(&self, repeat: Repeat, title: &str, within: &Within) -> Result<(), Halt> {
        if repeat.wait_s == 0 {
            return Ok(());
        }
        let wait = seconds(repeat.wait_s);
        self.now(format!(
            "Waiting {wait} to run {title} again{}",
            within.times
        ))
        .await;
        self.say(format!("Runs again in {wait}."), false).await;
        tokio::select! {
            () = tokio::time::sleep(Duration::from_secs(repeat.wait_s.into())) => Ok(()),
            () = self.stop.cancelled() => Err(Halt::Stopped),
        }
    }

    /// Adds a line of the chain's own to its output.
    pub(super) async fn say(&self, text: String, stderr: bool) {
        self.core.ui.update(|s| {
            if let Some(r) = s.command_runs.get_mut(&self.run.id) {
                let text = text.clone();
                r.push(OutputLine { stderr, text });
            }
        });
        self.tell_asker(text, stderr).await;
    }

    /// The same for the computer that asked, alone. One that left is told
    /// nothing more, and its run is being stopped.
    pub(super) async fn tell_asker(&self, text: String, stderr: bool) {
        if let Some(asker) = &self.run.asker {
            let line = CommandOutput::Line {
                stderr,
                text,
                open: false,
            };
            let _ = asker.out.send(line).await;
        }
    }

    /// Says what the chain is at, for as long as that lasts.
    async fn now(&self, at: String) {
        self.core.ui.update(|s| {
            if let Some(r) = s.command_runs.get_mut(&self.run.id) {
                r.at = Some(at.clone());
            }
        });
        if let Some(asker) = &self.run.asker {
            let _ = asker.out.send(CommandOutput::At(at)).await;
        }
    }
}

/// "2.1 Build", "group 2", "group 2, Prepare".
fn title(item: &Item<Command>, number: &str) -> String {
    match item {
        Item::Step(s) => format!("{number} {}", s.command.label),
        Item::Group(g) if g.name.is_empty() => format!("group {number}"),
        Item::Group(g) => format!("group {number}, {}", g.name),
    }
}
