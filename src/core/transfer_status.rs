//! The two read-only project checks share an approval and scan path.
use super::{Core, RunClock};
use crate::control::commands::{Offered, pick};
use crate::control::http::Reply;
use crate::control::run::{Collected, Ended, Reached, RunBody, never_started, result};
use crate::model::{Direction, Os};
use crate::net::{Connection, Printed};
use crate::protocol::{Request, Response};
use crate::transfer::inventory::Unfit;
use crate::transfer::status;
use anyhow::{bail, ensure};
use serde_json::json;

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
    /// `other` is the name of the computer asked.
    pub(super) fn lines(&self, other: &str) -> Vec<Printed> {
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
                        "Transfer needed. Likely direction is push, from this computer to {other}."
                    ),
                    Some(Direction::Pull) => format!(
                        "Transfer needed. Likely direction is pull, from {other} to this computer."
                    ),
                };
                vec![line(text)]
            }
            Self::Compared(d) => {
                let mut lines = vec![];
                if d.missing {
                    lines.push(line("This computer has no matching project.".into()));
                } else if d.description {
                    lines.push(line("The project descriptions differ.".into()));
                }
                // The app's own words for both: a computer may be named
                // anything, "this computer" too.
                for (title, paths) in [
                    ("Only on this computer", &d.here),
                    ("Only on the other computer", &d.there),
                    ("Different on both computers", &d.different),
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
                value["same"] = json!(
                    !d.missing
                        && !d.description
                        && d.here.count + d.there.count + d.different.count == 0
                );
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
        let failed = |e: anyhow::Error| Reply::error(502, format!("{e:#}"));
        let clock = RunClock::default();
        let check = async {
            let conn = self.reach_for_run(cmd.computer).await.map_err(failed)?;
            if pick(&self.known_offers(), &ask.want)? != cmd {
                return Err(Reply::error(
                    409,
                    "The command changed. Read the command list again.",
                ));
            }
            let checked = self.check_status(conn, cmd, true, || clock.start()).await;
            checked.map_err(failed)
        };
        let record = super::PastRun::status(cmd).track(&self.ui, &clock);
        let report = match tokio::time::timeout_at(by, check).await {
            Ok(Ok(d)) => d,
            Ok(Err(reply)) => {
                record.print(true, reply.why());
                record.finish(super::Outcome::Failed);
                return reply;
            }
            Err(_) => {
                record.finish(super::Outcome::TimedOut);
                return never_started(cmd, Reached::Nothing, ask.timeout);
            }
        };
        let mut out = Collected::with_room(crate::control::run::OUTPUT_ROOM);
        for line in report.lines(&cmd.computer_name) {
            record.print(line.stderr, line.text.as_str());
            out.push(line);
        }
        record.finish(super::Outcome::Completed);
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
                Response::Refused { reason } => bail!("{reason}"),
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
                Response::Refused { reason } => bail!("{reason}"),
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
            Response::Refused { reason } => bail!("{reason}"),
            _ => bail!("The other computer did not return a transfer status."),
        }
    }
}

#[cfg(test)]
#[path = "transfer_status_tests.rs"]
mod tests;
