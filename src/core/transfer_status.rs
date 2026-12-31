//! The two read-only project checks share an approval and scan path.
use super::{Core, Outcome, RunClock};
use crate::control::commands::{Offered, pick};
use crate::control::compare_said::HERE;
use crate::control::http::Reply;
use crate::control::run::{
    Collected, Ended, Reached, RunBody, never_started, not_run, result, still_comparing,
};
use crate::model::{Direction, Os};
use crate::net::{Connection, Printed, refused};
use crate::protocol::{Request, Response};
use crate::transfer::inventory::Unfit;
use crate::transfer::status;
use anyhow::{bail, ensure};
use serde_json::json;
use tokio::time::timeout_at;

/// Said in place of why a scan here failed, which could name a path, where
/// the scan gave no reason that names none (`Unfit`). The log has the
/// scan's own words.
const NOT_SCANNED: &str = "Could not read all of this computer's project folders: a folder may \
                           be missing, or a file in one could not be read. The log says more \
                           (Settings, Open log folder).";

/// Why this computer's own copy couldn't be read, for its own user: the
/// reason both computers are told, and with it the file a scan named.
fn unscanned(e: &anyhow::Error) -> String {
    let Some(unfit) = e.downcast_ref::<Unfit>() else {
        return NOT_SCANNED.into();
    };
    let said = unfit.said(true);
    let odd = e
        .downcast_ref::<crate::manifest::Unopenable>()
        .map(|f| &f.0);
    let held = e.downcast_ref::<crate::transfer::inventory::Held>();
    match odd.or(held.map(|f| &f.0)) {
        Some(file) => format!("{said} The file is `{}`.", crate::plain::line(file)),
        None => said,
    }
}

pub(super) enum Report {
    Status(Option<Direction>),
    Compared(crate::transfer::inventory::Differences),
}

impl Report {
    /// Whether the check found both copies alike.
    pub(super) fn same(&self) -> bool {
        match self {
            Self::Status(direction) => direction.is_none(),
            Self::Compared(d) => {
                let paths = d.here.count + d.there.count + d.different.count;
                !d.missing && !d.description && paths == 0
            }
        }
    }

    /// `other` is the name of the computer asked. `me` is this one's, where
    /// the lines are for a reader to whom it isn't "this computer".
    pub(super) fn lines(&self, other: &str, me: Option<&str>) -> Vec<Printed> {
        let here = me.unwrap_or(HERE);
        let line = |text: String| Printed {
            stderr: false,
            text,
            open: false,
        };
        match self {
            Self::Status(direction) => {
                let text = match direction {
                    None => "No transfer needed.".into(),
                    Some(Direction::Push) => format!(
                        "Transfer needed. Likely direction is push, from {here} to {other}."
                    ),
                    Some(Direction::Pull) => format!(
                        "Transfer needed. Likely direction is pull, from {other} to {here}."
                    ),
                };
                vec![line(text)]
            }
            Self::Compared(d) => {
                let mut lines = vec![];
                if d.missing {
                    let who = crate::chain::starting(here);
                    lines.push(line(format!("{who} has no matching project.")));
                } else if d.description {
                    lines.push(line("The project descriptions differ.".into()));
                }
                // The app's own words for both, where there are any: a
                // computer may be named anything, "this computer" too.
                let there = me.map_or("the other computer", |_| other);
                for (title, paths) in [
                    (format!("Only on {here}"), &d.here),
                    (format!("Only on {there}"), &d.there),
                    ("Different on both computers".into(), &d.different),
                ] {
                    if paths.count > 0 {
                        let all = crate::units::count(paths.count);
                        lines.push(line(format!("{title} ({all})")));
                        for path in &paths.listed {
                            lines.push(line(format!("  {}", crate::plain::line(path))));
                        }
                        // The rest are counted and not listed, or one list
                        // could push the others out of what a run keeps.
                        if paths.count > paths.listed.len() {
                            let shown = paths.listed.len();
                            lines.push(line(format!("Showing {shown} of these {all} paths.")));
                        }
                    }
                }
                if lines.is_empty() {
                    lines.push(line("The project files and description match.".into()));
                }
                lines
            }
        }
    }

    fn fields(&self, value: &mut serde_json::Value) {
        match self {
            Self::Status(direction) => {
                value["transfer_needed"] = json!(direction.is_some());
                value["direction"] = json!(direction.map(|d| match d {
                    Direction::Push => "push",
                    Direction::Pull => "pull",
                }));
            }
            Self::Compared(d) => {
                value["here"] = json!(!d.missing);
                value["description_changed"] = json!(d.description);
                value["same"] = json!(self.same());
                for (key, paths) in [
                    ("only_here", &d.here),
                    ("only_there", &d.there),
                    ("different", &d.different),
                ] {
                    value[key] = json!({"count": paths.count, "paths": paths.listed});
                    if paths.count > paths.listed.len() {
                        value["truncated"] = json!(true);
                    }
                }
            }
        }
    }
}

impl Core {
    pub(super) async fn status_reply(
        &self,
        ask: &RunBody,
        cmd: &Offered,
        by: tokio::time::Instant,
    ) -> Reply {
        if !ask.inputs.is_empty() {
            return Reply::error(400, format!("{} takes no inputs.", cmd.command.label));
        }
        if let Some(off) = self.transfers_off().await {
            return off;
        }
        let clock = RunClock::default();
        let wrong = |reply| (Outcome::Failed, reply);
        let failed = |e| wrong(not_run(&e, &cmd.computer_name));
        let late = |reply| Err((Outcome::TimedOut, reply));
        let check = async {
            let conn = match timeout_at(by, self.reach_for_run(cmd.computer)).await {
                Ok(conn) => conn.map_err(failed)?,
                Err(_) => return late(never_started(cmd, Reached::Nothing, ask.timeout)),
            };
            if pick(&self.known_offers(), &ask.want).map_err(wrong)? != cmd {
                let changed = "The command changed. Read the command list again.";
                return Err(wrong(Reply::error(409, changed)));
            }
            let checked = self.check_status(conn, cmd, true, || clock.start());
            match timeout_at(by, checked).await {
                Ok(checked) => checked.map_err(failed),
                // Nobody had approved it, or both copies were being read.
                Err(_) => late(match clock.read() {
                    None => never_started(cmd, Reached::Asked, ask.timeout),
                    Some(_) => still_comparing(cmd, ask.timeout),
                }),
            }
        };
        let record = super::PastRun::status(cmd).track(&self.ui, &clock);
        let report = match check.await {
            Ok(report) => report,
            Err((outcome, reply)) => {
                // That its time ran out is how it ended.
                if outcome == Outcome::Failed {
                    record.print(true, reply.why());
                }
                record.finish(outcome);
                return reply;
            }
        };
        let mut out = Collected::with_room(crate::control::run::OUTPUT_ROOM);
        for line in report.lines(&cmd.computer_name, None) {
            record.print(line.stderr, line.text.as_str());
            out.push(line);
        }
        record.finish(Outcome::Completed);
        if let Some(off) = self.transfers_off().await {
            return off;
        }
        let took = clock.read().unwrap_or_default();
        let mut value = result(cmd, &out, &Ended::Exited(Some(0)), took);
        report.fields(&mut value);
        Reply::json(200, &value)
    }

    /// `begins` is called once nobody's approval is waited for any more.
    pub(super) async fn check_status(
        &self,
        mut conn: Connection,
        cmd: &Offered,
        program: bool,
        begins: impl FnOnce(),
    ) -> anyhow::Result<Report> {
        let peer = cmd.computer;
        let (project, command) = (cmd.command.project, cmd.command.id);
        let local = {
            let s = self.ui.lock();
            let offers = s
                .remote_commands
                .get(&peer)
                .ok_or_else(|| anyhow::anyhow!("Refresh the command list."))?;
            let local = s.projects.iter().find(|p| {
                s.for_project(p, offers)
                    .iter()
                    .any(|c| c.id == command && c.project == project)
            });
            if local.is_none()
                && s.projects
                    .iter()
                    .any(|p| crate::transfer::link::same_name(&p.name, &cmd.command.project_name))
            {
                bail!("More than one project may match. Give the projects distinct names.");
            }
            local.cloned()
        };
        if cmd.command.gated {
            match conn
                .request(&Request::ApproveFiles { project, command })
                .await?
            {
                Response::Ok => (),
                Response::Refused { reason } => return Err(refused(reason)),
                _ => bail!("The other computer did not approve the status check."),
            }
        }
        begins();
        let detailed =
            cmd.command.builtin.as_deref() == Some(crate::remote_commands::COMPARE_PROJECT);
        let scan = match local {
            Some(p) => {
                let scanned =
                    status::summarize(&self.shared, &p, peer, cmd.command.os, detailed).await;
                Some(scanned.map_err(|e| {
                    // What the user is told may name no file; this does.
                    let why = format!("{e:#}");
                    let why = crate::logging::one_line(&why);
                    tracing::warn!("could not read {:?} for a check: {why}", p.name);
                    anyhow::anyhow!(unscanned(&e))
                })?)
            }
            None => None,
        };
        ensure!(
            !program || self.transfers_off().await.is_none(),
            "Program transfers are off."
        );
        ensure!(
            self.shared.peers.read().await.iter().any(|p| p.id == peer),
            "The computer is no longer paired."
        );
        if detailed {
            let req = Request::CompareProject {
                project,
                command,
                from_os: Os::current(),
            };
            let other = match conn.request(&req).await? {
                Response::Compared(inventory) => inventory,
                Response::Refused { reason } => return Err(refused(reason)),
                _ => bail!("The other computer did not return a comparison."),
            };
            let here = scan.and_then(|(_, inventory)| inventory);
            let compared =
                tokio::task::spawn_blocking(move || other.compare(here.as_ref())).await?;
            return Ok(Report::Compared(compared));
        }
        let request = Request::TransferStatus {
            project,
            command,
            from_os: Os::current(),
            summary: scan.map(|(summary, _)| summary),
        };
        match conn.request(&request).await? {
            Response::TransferStatus(d) => Ok(Report::Status(d)),
            Response::Refused { reason } => Err(refused(reason)),
            _ => bail!("The other computer did not return a transfer status."),
        }
    }
}

#[cfg(test)]
#[path = "transfer_status_tests.rs"]
mod tests;
