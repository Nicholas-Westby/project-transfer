//! The steps of a chain as they run: which come next, how often, and what
//! is said of each in the chain's output.

use super::chain_run::ChainRun;
use super::state::{OutputLine, RunStatus};
use super::{Core, lock};
use crate::chain::{Before, Item, Ready, Repeat, Until, capital, number, seconds, titled};
use crate::commands::CommandOutput;
use crate::protocol::StepRun;
use std::pin::Pin;
use std::sync::Mutex;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// How a step went: None when it passed, or else what failed first in it.
pub(super) type Went = Option<RunStatus>;

/// Why a chain ends before its steps do.
pub(super) enum Halt {
    Stopped,
    /// A change, a refusal or a rate limit prevents further steps.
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
    /// How often each of its commands ran, in the order they stand.
    tries: Mutex<Vec<u32>>,
}

/// One command of the chain, one of the times it runs.
pub(super) struct Turn<'a> {
    pub(super) step: &'a Ready,
    /// Its place among the chain's commands.
    pub(super) at: usize,
    /// Its number, such as "2.1".
    pub(super) number: &'a str,
    /// What the chain is at while it runs.
    pub(super) running: String,
}

/// The group whose steps run.
#[derive(Clone, Default)]
struct Within {
    /// Its number, or "" for the chain itself.
    number: String,
    /// Which time it is for it and each group around it that repeats.
    times: String,
}

impl<'s> Steps<'s> {
    pub(super) fn new(core: &'s Core, run: &'s ChainRun, stop: &'s CancellationToken) -> Self {
        let tries = Mutex::new(vec![0; run.args.len()]);
        Steps {
            core,
            run,
            stop,
            tries,
        }
    }

    pub(super) async fn run(&self) -> Result<Went, Halt> {
        self.list(&self.run.steps.steps, Within::default(), 0).await
    }

    /// `first` is how many commands stand in the chain before `items`.
    fn list<'a>(
        &'a self,
        items: &'a [Item<Ready>],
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
        item: &Item<Ready>,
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
        item: &Item<Ready>,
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
                let running = format!("Running {heading}{}", within.times);
                self.now(running.clone()).await;
                self.say(heading, false).await;
                let turn = Turn {
                    step: &s.command,
                    at,
                    number,
                    running,
                };
                self.command(turn).await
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

    /// Which time the command at `at` is about to run, from 1.
    pub(super) fn count(&self, at: usize) -> u32 {
        let mut tries = lock(&self.tries);
        tries[at] += 1;
        tries[at]
    }

    /// Adds a line of the chain's own to its output.
    pub(super) async fn say(&self, text: String, stderr: bool) {
        self.show(&text, stderr);
        self.tell_asker(text, stderr).await;
    }

    /// The same for the line that says how a step went.
    pub(super) async fn say_went(&self, text: String, stderr: bool, run: StepRun) {
        self.show(&text, stderr);
        if let Some(asker) = &self.run.asker {
            let went = CommandOutput::Step { stderr, text, run };
            let _ = asker.out.send(went).await;
        }
    }

    /// Adds a line to the output here alone, which another computer that
    /// asked for the run doesn't get.
    pub(super) fn show(&self, text: &str, stderr: bool) {
        let line = OutputLine::new(stderr, text);
        self.core.ui.update(|s| {
            if let Some(r) = s.command_runs.get_mut(&self.run.id) {
                r.push(line.clone());
            }
            s.history.print(self.run.entry, &line, false);
        });
    }

    /// Tells the computer that asked, alone. One that left is told nothing
    /// more, and its run is being stopped.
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
    pub(super) async fn now(&self, at: String) {
        self.core.ui.update(|s| {
            if let Some(r) = s.command_runs.get_mut(&self.run.id) {
                r.at = Some(at.clone());
            }
        });
        if let Some(asker) = &self.run.asker {
            let (ran, still) = (self.run.clock.read(), self.run.clock.still());
            let now = CommandOutput::At { at, ran, still };
            let _ = asker.out.send(now).await;
        }
    }
}

/// "2.1 Build", "2.1 Format · shared-tools", "group 2", "group 2, Prepare".
fn title(item: &Item<Ready>, number: &str) -> String {
    match item {
        Item::Step(s) => {
            let (label, from) = (&s.command.command.label, s.command.from.as_deref());
            format!("{number} {}", titled(label, from))
        }
        Item::Group(g) if g.name.is_empty() => format!("group {number}"),
        Item::Group(g) => format!("group {number}, {}", g.name),
    }
}
