//! This computer's user accepts or rejects what a paired computer
//! proposed. Accepting saves what the sheet showed, held to the rules as
//! things are then: the command a change is to may have changed since, a
//! command of the same name come, or an input type its user made changed
//! or gone from their Settings. What can't be accepted keeps waiting, with
//! the reason beside it. A decision that reaches a proposal after it ended
//! another way, taken back say, saves nothing, and the window says so.
//!
//! A new command runs for the computer that proposed it alone, and stays
//! on this computer as every command that runs for others does; a change
//! keeps who may run the command. Either way what runs is the text
//! accepted, by its hash (`remote_commands::edited_here`).

use super::Core;
use super::commands::{live_command, new_command};
use super::projects::{Edit, project};
use crate::input_types::CustomType;
use crate::model::{Command, CommandId, InstanceId, Os, Project};
use crate::proposals::ended::{self, How};
use crate::proposals::{
    Decide, Decision, Item, ProposalId, State, What, alike, kinds_said, shown, tidy_reply,
};
use crate::remote_commands::{self, PULL_FILES, PULL_FILES_LABEL};
use crate::shared_commands::stamp_after;
use crate::transfer::projects::now_ms;
use anyhow::bail;

impl Core {
    pub(super) async fn decide_proposal(&self, d: Decide) -> anyhow::Result<()> {
        let mut book = self.proposals.book.lock().await;
        let paired = !self.paired_among(&[d.from]).await.is_empty();
        let Some(r) = book.received_mut(d.from, d.id) else {
            let why = "the computer that made the proposal was unpaired";
            return self.too_late(d.id, How::Unpaired, why);
        };
        // None of what it decides waits: it came after the proposal
        // ended. Ended by a decision here, it was decided already; ended any
        // other way, nothing of it was saved.
        let waits = |at: &usize| r.items.get(*at).is_some_and(|i| i.state.waiting());
        if !d.items.iter().any(|(at, _)| waits(at)) {
            let how = ended::how(r);
            let why = match how {
                How::Decided => return Ok(()),
                How::Withdrawn => format!("{} took its proposal back", r.from_name),
                How::TurnedAway => "proposals were turned off, which turned it away".into(),
                How::Unpaired => "the computer that made the proposal was unpaired".into(),
            };
            return self.too_late(d.id, how, &why);
        }
        let from_name = r.from_name.clone();
        r.reply = tidy_reply(&d.reply);
        // As the user's Settings have them now: what the sheet showed.
        let custom = self.shared.settings.read().await.input_types.clone();
        let mut rejected = Vec::new();
        for (at, decision) in &d.items {
            let Some(item) = r.items.get_mut(*at).filter(|i| i.state.waiting()) else {
                continue;
            };
            item.problem = None;
            match decision {
                Decision::Reject => {
                    item.state = State::Rejected;
                    rejected.push(item.kind());
                }
                Decision::Accept { .. } if !paired => {
                    item.problem = Some(format!(
                        "{from_name} is no longer paired with this computer, so nothing it \
                         proposed can be accepted. Reject it."
                    ));
                }
                Decision::Accept { shown } => {
                    match self.accept(d.from, &from_name, item, shown, &custom).await {
                        Ok(command) => item.state = State::Accepted { command },
                        Err(why) => item.problem = Some(why),
                    }
                }
            }
        }
        let deleted = r.items.iter().any(|i| {
            matches!(i.what, What::Delete { .. }) && matches!(i.state, State::Accepted { .. })
        });
        r.finish(now_ms());
        self.keep_or_log(&book);
        self.show_proposals(&book);
        drop(book);
        if deleted {
            self.stop_runs_taken_back().await;
        }
        if !rejected.is_empty() {
            self.ui.info(format!(
                "Rejected {}, as proposed by {from_name}.",
                kinds_said(&rejected)
            ));
        }
        Ok(())
    }

    /// A decision that reached a proposal after it ended `how`, for `why`:
    /// nothing of it was saved, which the window says.
    fn too_late(&self, id: ProposalId, how: How, why: &str) -> anyhow::Result<()> {
        self.ui
            .update(|s| ended::too_late(&mut s.proposals_ended, id, how));
        bail!("Nothing you decided was saved: {why} before your decision reached it.")
    }

    /// Saves what accepting `item` makes, its input types as `custom`, the
    /// user's Settings, has them, or says why it can't.
    async fn accept(
        &self,
        from: InstanceId,
        from_name: &str,
        item: &Item,
        shown_then: &str,
        custom: &[CustomType],
    ) -> Result<CommandId, String> {
        let mut made = None;
        let done = self
            .edit_commands(|all, _| {
                let now = shown(item, all, custom);
                if let Some(why) = now.as_ref().and_then(|s| s.unacceptable()) {
                    return Err(why);
                }
                let (now, saved) = match now {
                    Some(s) => (s.hash, Some(s.after)),
                    None => (String::new(), None),
                };
                if now != shown_then {
                    return Err(CHANGED.into());
                }
                let p = project(all, item.project)?;
                let (id, said) = apply(p, item, saved, from, from_name)?;
                made = Some(id);
                Ok(said)
            })
            .await;
        match (done, made) {
            (Ok(()), Some(id)) => Ok(id),
            (Err(e), _) => Err(format!("{e:#}")),
            (Ok(()), None) => Err(CHANGED.into()),
        }
    }
}

const CHANGED: &str = "This changed since it showed. Look it over again.";

/// Makes the change `item` asks for in `p`: for a command, `saved`, what
/// the sheet showed.
fn apply(
    p: &mut Project,
    item: &Item,
    saved: Option<crate::command_text::CommandText>,
    from: InstanceId,
    from_name: &str,
) -> Edit<(CommandId, String)> {
    let name = p.name.clone();
    match (&item.what, saved) {
        (What::New(n), Some(text)) => {
            free(p, &n.label, None)?;
            let mut c = new_command(&text, Os::current(), now_ms(), None);
            remote_commands::allow(&mut c, &[from], now_ms());
            let id = c.id;
            p.commands.push(c);
            Ok((
                id,
                format!(
                    "Added command `{}` to `{name}`, as {from_name} proposed. It runs on this \
                     computer whenever {from_name} asks.",
                    n.label
                ),
            ))
        }
        (What::Change(change), Some(after)) => {
            let before = live_command(p, change.command)?;
            if !remote_commands::allowed(before, from) || remote_commands::builtin(before).is_some()
            {
                return Err(format!(
                    "`{}` no longer runs for {from_name}, so the change can't be accepted. \
                     Reject it.",
                    before.label
                ));
            }
            if after.label != before.label {
                free(p, &after.label, Some(change.command))?;
            }
            let c = live_command(p, change.command)?;
            let was = std::mem::replace(&mut c.label, after.label.clone());
            (c.line, c.description) = (after.line, after.description);
            c.input_types = after.types;
            c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms());
            remote_commands::edited_here(c);
            let others = match ran_for_more(c, from) {
                true => " It runs as changed for the other computers ticked for it too.",
                false => "",
            };
            Ok((
                c.id,
                format!("Changed command `{was}` in `{name}`, as {from_name} proposed.{others}"),
            ))
        }
        (What::Delete { command, .. }, Some(_)) => {
            let c = live_command(p, *command)?;
            if !remote_commands::allowed(c, from) {
                return Err(format!(
                    "This command no longer runs for {from_name}. Reject the deletion."
                ));
            }
            let label = c.label.clone();
            remote_commands::deleted_here(c);
            c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms());
            Ok((
                *command,
                format!("Deleted command `{label}` from `{name}` as {from_name} proposed."),
            ))
        }
        (What::New(_) | What::Change(_) | What::Delete { .. }, None) => {
            Err("The command this change is to is gone from this computer. Reject it.".into())
        }
        (What::PushFiles, None) => Err(CHANGED.into()),
        (What::PushFiles, Some(_)) => {
            if p.commands.iter().any(|c| {
                !c.deleted && remote_commands::builtin(c) == Some(remote_commands::PUSH_FILES)
            }) {
                return Err(format!(
                    "`{name}` has Push files now. Review its permissions in the project and reject this proposal."
                ));
            }
            let c = remote_commands::push_files(&[from], now_ms());
            let id = c.id;
            p.commands.push(c);
            Ok((
                id,
                format!(
                    "Added Push files to `{name}`. {from_name} can now replace and delete project files."
                ),
            ))
        }
        (What::PullFiles, _) => {
            let has = |c: &Command| !c.deleted && remote_commands::builtin(c) == Some(PULL_FILES);
            if p.commands.iter().any(has) {
                return Err(format!(
                    "`{name}` has `{PULL_FILES_LABEL}` now. To let {from_name} pull its files, \
                     tick it for `{PULL_FILES_LABEL}` there, and reject this."
                ));
            }
            let c = remote_commands::pull_files(&[from], now_ms());
            let id = c.id;
            p.commands.push(c);
            Ok((
                id,
                format!(
                    "Added `{PULL_FILES_LABEL}` to `{name}`, as {from_name} proposed. \
                     {from_name} can copy its files from this computer whenever it asks."
                ),
            ))
        }
    }
}

/// Whether `c` runs for computers besides `from`.
fn ran_for_more(c: &Command, from: InstanceId) -> bool {
    c.remote
        .as_ref()
        .is_some_and(|r| r.computers.iter().any(|id| *id != from))
}

/// No two live commands of a project have names that read alike
/// (`proposals::alike`): a program finds one by its name, and a person
/// tells them apart by it.
fn free(p: &Project, label: &str, itself: Option<CommandId>) -> Edit<()> {
    let same = |c: &&Command| !c.deleted && Some(c.id) != itself && alike(&c.label, label);
    match p.commands.iter().find(same) {
        Some(c) => {
            let reads = match c.label == label {
                true => String::new(),
                false => format!(", which reads like `{label}`"),
            };
            Err(format!(
                "`{}` has a command named `{}` now{reads}. Rename that one, or reject this.",
                p.name, c.label
            ))
        }
        None => Ok(()),
    }
}
