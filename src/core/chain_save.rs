//! Saving a chain, with who may run it here, and keeping the chains that
//! other computers run in step with this computer's user as they edit the
//! commands in them.

use super::Core;
use super::commands::{live_command, new_command};
use super::projects::{Edit, project, required};
use super::remote_allow::runs_for;
use super::transfer_words::name_list;
use crate::chain::{self, AllowedText, Chain};
use crate::command_text::{CommandText, name_problem};
use crate::model::{Command, CommandId, InstanceId, Os, Project, ProjectId};
use crate::shared_commands::stamp_after;
use crate::transfer::projects::now_ms;

/// A chain as its user saves it.
#[derive(Clone, Debug, PartialEq)]
pub struct ChainEdit {
    pub project: ProjectId,
    /// None for a new one.
    pub id: Option<CommandId>,
    pub name: String,
    pub description: String,
    pub steps: Chain,
    /// The paired computers ticked to run it here.
    pub computers: Vec<InstanceId>,
    pub gated: bool,
    pub minimum_s: Option<std::num::NonZeroU32>,
    pub share: bool,
    /// The texts of its commands as the sheet showed them, which are all
    /// that those computers may run with it.
    pub seen: Vec<AllowedText>,
}

impl Core {
    pub(super) async fn save_chain(&self, e: ChainEdit) -> anyhow::Result<()> {
        let paired = self.paired_among(&e.computers).await;
        self.edit_commands(|all, library| {
            let (ids, names): (Vec<InstanceId>, Vec<String>) = paired.into_iter().unzip();
            let name = required(&e.name, "Give the chain a name.")?;
            let p = project(all, e.project)?;
            let was = p.commands.iter().find(|c| Some(c.id) == e.id);
            if let Some(why) = name_problem(&name, was.map(|c| c.label.as_str())) {
                return Err(why);
            }
            e.steps.check(p)?;
            let text = CommandText::new(name, "").described(e.description).tidied();
            let id = match e.id {
                Some(id) => {
                    let c = live_command(p, id)?;
                    if c.chain.is_none() {
                        return Err("This command is no longer a chain.".into());
                    }
                    c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms());
                    id
                }
                None => {
                    let c = new_command(&text, Os::current(), now_ms(), None);
                    p.commands.push(c);
                    p.commands[p.commands.len() - 1].id
                }
            };
            let c = live_command(p, id)?;
            (c.label, c.description) = (text.label, text.description);
            c.chain = Some(e.steps.tidied());
            c.minimum_s = e.minimum_s;
            chain::allow(c, ids, e.seen);
            if let Some(r) = &mut c.remote {
                r.gated = e.gated;
            }
            let c = c.clone();
            let said = format!(
                "Saved chain `{}` in `{}`.{}",
                c.label,
                p.name,
                for_whom(p, &c, &names)
            );
            if e.share || c.linked_to.is_some() {
                super::chain_library::publish(all, library, e.project, id)?;
            }
            Ok(said)
        })
        .await?;
        self.stop_runs_taken_back().await;
        Ok(())
    }
}

/// Who runs the chain `c` from here on, or why nobody does yet.
fn for_whom(p: &Project, c: &Command, names: &[String]) -> String {
    let (Some(steps), Some(r)) = (&c.chain, &c.remote) else {
        return String::new();
    };
    let changed = chain::changed(p, steps, r);
    if changed.is_empty() {
        if r.gated {
            return format!(" Each run for {} needs your approval.", name_list(names));
        }
        return format!(" It {}", runs_for(names));
    }
    let changed: Vec<String> = changed.iter().map(|c| format!("`{}`", c.label)).collect();
    format!(
        " {} changed while you edited it, so no other computer can run it yet. Open Edit, look \
         the chain over and save it again.",
        name_list(&changed)
    )
}

/// A transfer can bring the same command id into another project. Only
/// an edit to a shared command applies across projects.
pub(super) fn command_edited(p: &mut Project, id: CommandId, now: &str) -> String {
    let here = std::slice::from_mut(p);
    let edited = |c: &Command| c.id == id;
    chain::text_edited(here, edited, None, now);
    chains_follow(here, edited)
}

/// The chains among `all` that other computers run and that have one of
/// the commands `which` picks in them, after a sentence saying that its
/// user edited it. Empty when there is none.
pub(super) fn chains_follow(all: &[Project], which: impl Fn(&Command) -> bool) -> String {
    let mut names: Vec<String> = Vec::new();
    for p in all {
        for c in p.commands.iter().filter(|c| which(c)) {
            for chain in chain::run_by_others(p, c.id) {
                let name = format!("`{}`", chain.label);
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    }
    match names.len() {
        0 => String::new(),
        1 => format!(
            " The chain {}, which other computers run, runs it as it is now.",
            names[0]
        ),
        _ => format!(
            " The chains {}, which other computers run, run it as it is now.",
            name_list(&names)
        ),
    }
}

/// Every command that follows shared command `id`.
pub(super) fn linked(id: crate::model::SharedCommandId) -> impl Fn(&Command) -> bool {
    move |c| !c.deleted && c.linked_to == Some(id)
}

/// Why `c` isn't to have its text or its computers set as a command's are.
pub(super) fn not_a_command(c: &Command) -> Edit<()> {
    match c.chain.is_some() {
        true => Err(format!(
            "`{}` is a chain. Its own editor says what it runs, and for whom.",
            c.label
        )),
        false => Ok(()),
    }
}
