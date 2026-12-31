//! Compare project and Transfer status as a step of a chain
//! (`chain::BuiltIn`): how the project's two copies differ, which writes
//! nothing. The step fails where they do, so that a later one can go by it.

use super::chain_built_in::{Doing, ForAll, Other, Waits};
use super::chain_steps::{Halt, Steps};
use super::peers::NOT_PAIRED;
use super::state::RunStatus;
use super::transfer_status::Report;
use crate::control::compare_said::{Copies, same};
use crate::model::ProjectId;
use crate::remote_commands::{COMPARE_PROJECT, TRANSFER_STATUS};
use crate::transfer::{Stage, compare, link};
use anyhow::{Context, bail};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

/// Whether the copies match, and what is said of that.
struct Looked {
    same: bool,
    lines: Vec<String>,
}

impl Steps<'_> {
    pub(super) async fn compared(&self, doing: &Doing<'_>, names: bool) -> Result<RunStatus, Halt> {
        let (tell, mut at) = unbounded_channel();
        let looked = self.watched(self.look(doing, names, tell), &mut at).await?;
        let looked = match looked {
            Ok(looked) => looked,
            Err(e) => return Ok(self.wrong(doing, &e, false)),
        };
        for line in looked.lines {
            self.say(line, false).await;
        }
        Ok(RunStatus::Exited(Some(i32::from(!looked.same))))
    }

    /// Compares the project's two copies, which writes nothing: by what a
    /// push or a pull would read, or else by a grant for just this.
    async fn look(
        &self,
        doing: &Doing<'_>,
        names: bool,
        tell: UnboundedSender<String>,
    ) -> anyhow::Result<Looked> {
        let (core, id) = (self.core, self.run.project.id);
        let other = self.other(doing.b).await?;
        let waits = Waits::new(self, doing, &other.name, &tell);
        let mut reached = {
            let peers = core.shared.peers.read().await;
            let peer = peers.iter().find(|p| p.id == other.id).cloned();
            drop(peers);
            let peer = peer.context(ForAll(NOT_PAIRED.into()))?;
            let reached = core.reach(&peer).await;
            reached.map_err(|e| self.unreached(e, &other.name))?
        };
        let there = {
            let all = core.shared.projects.read().await;
            let mine = all.iter().find(|p| p.id == id);
            let there = mine.and_then(|p| link::counterpart(&all, p, &reached.projects));
            there.unwrap_or(id)
        };
        let allows = reached.allows;
        let copies = allows.may_push_to_me
            || allows.may_pull_from_me
            || reached.push_offers.contains(&there)
            || reached.pull_offers.contains(&there);
        if !copies {
            let report = self
                .by_grant(&other, there, names, reached.conn, (doing.here, &waits))
                .await?;
            let me = self.run.asker.as_ref().map(|_| doing.here);
            let lines = report.lines(&other.name, me).into_iter();
            return Ok(Looked {
                same: report.same(),
                lines: lines.map(|l| l.text).collect(),
            });
        }
        let theirs = reached.projects.clone();
        let told = |stage| waits.reached(stage);
        let found = compare::compare(&mut reached.conn, &core.shared, id, &theirs, told).await?;
        let said = Copies {
            project: &self.run.project.name,
            here: doing.here,
            there: &other.name,
        };
        let text = match names {
            true => said.listed(&found).0 + said.note(&found),
            false => said.summed(&found),
        };
        Ok(Looked {
            same: same(&found),
            lines: text.lines().map(String::from).collect(),
        })
    }

    /// By Transfer status or Compare project, which the other computer
    /// offers this one for its project `there`.
    async fn by_grant(
        &self,
        other: &Other,
        there: ProjectId,
        names: bool,
        conn: crate::net::Connection,
        (here, waits): (&str, &Waits<'_>),
    ) -> anyhow::Result<Report> {
        let offers = self.core.known_offers().into_iter();
        let offers: Vec<_> = offers
            .filter(|o| o.computer == other.id && o.command.project == there)
            .collect();
        let of = |kind: &str| {
            let mut offers = offers.iter();
            offers.find(|o| o.command.builtin.as_deref() == Some(kind))
        };
        let grant = match names {
            true => of(COMPARE_PROJECT),
            false => of(TRANSFER_STATUS).or(of(COMPARE_PROJECT)),
        };
        let Some(grant) = grant else {
            let (name, project) = (&other.name, &self.run.project.name);
            bail!(ForAll(format!(
                "{name} doesn't let {here} compare `{project}` with its copy. On {name}, allow \
                 {here} a push or a pull, or tick it for Compare project."
            )));
        };
        if grant.command.gated {
            waits.reached(Stage::Asked);
        }
        let begins = || waits.reached(Stage::Cleared);
        self.core.check_status(conn, grant, false, begins).await
    }
}
