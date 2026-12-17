//! Validate the proposed actions and bind names to stable row identities
//! before a person sees them. A later rename cannot redirect a move.
use super::Plan;
use crate::model::{Project, groups::Change};
use crate::proposals::{Here, Item, Runs, What, command_name, text};
use crate::{plain, remote_commands};

pub(in crate::proposals) fn words(edits: &[Change]) -> Result<(), String> {
    if !(1..=32).contains(&edits.len()) {
        return Err("Use 1 to 32 edits in groups.".into());
    }
    let name = |s: &str| {
        if s.is_empty()
            || s.chars().count() > 60
            || plain::name(s) != s
            || text::tidy_label(s) != s
            || text::one_line(s, "Group name").is_some()
        {
            return Err("Use 1 to 60 visible characters with single spaces for a group name.");
        }
        Ok(())
    };
    for edit in edits {
        match edit {
            Change::Sort { .. } => {}
            Change::Move {
                group,
                computer,
                command,
                ..
            } => {
                name(group)?;
                if computer.is_some() {
                    return Err(
                        "Move a command on the host. Leave out computer in a group edit.".into(),
                    );
                }
                if command.trim() != command {
                    return Err("Leave out spaces or line breaks around a command name.".into());
                }
                if let Some(why) = text::label(command) {
                    return Err(why);
                }
            }
            Change::Rename { group, name: new } => {
                name(group)?;
                name(new)?;
            }
            Change::Create { group } | Change::Reorder { group, .. } | Change::Delete { group } => {
                name(group)?
            }
        }
    }
    Ok(())
}

pub(in crate::proposals) fn plan(
    p: &Project,
    edits: &[Change],
    here: &Here,
    earlier: &[Item],
) -> Result<Plan, String> {
    if earlier
        .iter()
        .any(|i| i.project == p.id && matches!(i.what, What::Groups(_)))
    {
        return Err("Put this project's group edits in one groups item.".into());
    }
    let mut targets = vec![];
    for edit in edits {
        let Change::Move { command, .. } = edit else {
            continue;
        };
        let mut matches = vec![];
        for (at, i) in earlier
            .iter()
            .enumerate()
            .filter(|(_, i)| i.project == p.id)
        {
            let name = match &i.what {
                What::New(_) | What::NewChain(_) | What::PullFiles | What::PushFiles => {
                    command_name(i, here.projects)
                }
                What::Change(c) => c.label.clone().unwrap_or_default(),
                What::ChangeChain(c) => c.label.clone().unwrap_or_default(),
                _ => continue,
            };
            if plain::same(command, &name) {
                matches.push(Runs::Item(at));
            }
        }
        for c in p
            .commands
            .iter()
            .filter(|c| remote_commands::allowed(p, c, here.from))
        {
            if plain::names(command, &c.label, c.id) {
                let change = earlier.iter().position(|i| {
                    i.project == p.id && crate::proposals::parts::changes(i) == Some(c.id)
                });
                let target = change.map_or(Runs::Command(c.id), Runs::Item);
                if !matches.contains(&target) {
                    matches.push(target);
                }
            }
        }
        let [target] = matches.as_slice() else {
            return Err("Move a command or chain offered to this computer by name or id, or put the item adding it before groups.".into());
        };
        targets.push(*target);
    }
    let plan = Plan {
        edits: edits.to_vec(),
        targets,
    };
    plan.preview(p, here.from, earlier, here.orders.get(&p.id))
        .map_err(super::Unfit::for_program)?;
    Ok(plan)
}
