//! Accepting a chain a paired computer proposed, or a change to one. Every
//! command it runs is this project's by then, and the texts saved with it
//! are the ones the sheet showed: accepting compared the two a moment
//! before, under the lock this runs in.

use super::commands::{live_command, new_command};
use super::projects::Edit;
use super::proposed_apply::{By, free, ran_for_more};
use crate::chain;
use crate::command_text::CommandText;
use crate::model::{CommandId, Os, Project};
use crate::proposals::{ChainChange, Item, NewChain, placed};
use crate::remote_commands;
use crate::shared_commands::stamp_after;
use crate::transfer::projects::now_ms;

pub(super) fn add(
    p: &mut Project,
    n: &NewChain,
    items: &[Item],
    by: By<'_>,
) -> Edit<(CommandId, String)> {
    free(p, &n.label, None)?;
    let steps = placed(&n.steps, items)?.tidied();
    steps.check(p)?;
    let text = CommandText::new(&n.label, "").described(&n.description);
    let mut c = new_command(&text, Os::current(), now_ms(), None);
    let texts = steps.texts(p);
    c.chain = Some(steps);
    chain::allow(&mut c, vec![by.id], texts);
    let id = c.id;
    p.commands.push(c);
    let name = by.name;
    Ok((
        id,
        format!(
            "Added chain `{}` to `{}`, as {name} proposed. It runs on this computer whenever \
             {name} asks.",
            n.label, p.name
        ),
    ))
}

pub(super) fn change(
    p: &mut Project,
    change: &ChainChange,
    after: CommandText,
    items: &[Item],
    by: By<'_>,
) -> Edit<(CommandId, String)> {
    let now = live_command(p, change.command)?.clone();
    if !remote_commands::allowed(p, &now, by.id) {
        return Err(format!(
            "`{}` no longer runs for {}, so the change can't be accepted. Reject it.",
            now.label, by.name
        ));
    }
    let Some(is) = &now.chain else {
        return Err(format!(
            "`{}` is no longer a chain, so the change can't be accepted. Reject it.",
            now.label
        ));
    };
    if after.label != now.label {
        free(p, &after.label, Some(now.id))?;
    }
    let steps = match &change.steps {
        Some(steps) => placed(steps, items)?.tidied(),
        None => is.clone(),
    };
    steps.check(p)?;
    let texts = steps.texts(p);
    let name = p.name.clone();
    let c = live_command(p, now.id)?;
    (c.label, c.description) = (after.label, after.description);
    c.chain = Some(steps);
    c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms());
    let computers = c.remote.as_ref().map(|r| r.computers.clone());
    chain::allow(c, computers.unwrap_or_default(), texts);
    let others = match ran_for_more(c, by.id) {
        true => " It runs as changed for the other computers ticked for it too.",
        false => "",
    };
    Ok((
        c.id,
        format!(
            "Changed chain `{}` in `{name}`, as {} proposed.{others}",
            now.label, by.name
        ),
    ))
}
