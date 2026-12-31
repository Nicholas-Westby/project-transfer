//! Validate the proposed actions and bind names to stable row identities
//! before a person sees them. A later rename cannot redirect a move.
use super::Plan;
use crate::model::groups::{self, Change};
use crate::model::{Project, outline::LEVELS};
use crate::proposals::{Here, Item, Runs, What, command_name, text};
use crate::{plain, remote_commands};

pub(in crate::proposals) fn words(edits: &[Change]) -> Result<(), String> {
    if !(1..=32).contains(&edits.len()) {
        return Err("Use 1 to 32 edits in groups.".into());
    }
    let one = |s: &str| {
        !s.is_empty()
            && s.chars().count() <= 60
            && plain::name(s) == s
            && text::tidy_label(s) == s
            && text::one_line(s, "Group name").is_none()
    };
    // The names of the groups it is in come before its own.
    let name = |s: &str| {
        let apart = s.trim() == s && groups::parts(s).all(one);
        if !apart || groups::parts(s).count() > 2 * LEVELS {
            return Err("Use 1 to 60 visible characters with single spaces for a group name.");
        }
        Ok(())
    };
    for (index, edit) in edits.iter().enumerate() {
        let at = match edit {
            Change::Move { position, .. } => *position,
            Change::Reorder { position, .. } => Some(*position),
            _ => None,
        };
        if at == Some(0) {
            return Err(format!(
                "Group edit {} failed. Choose a valid position starting at 1.",
                index + 1
            ));
        }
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
    // Else it could try one name after another until a command has it.
    let any = here.both.contains(&p.id);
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
                What::New(_)
                | What::NewChain(_)
                | What::PullFiles
                | What::PushFiles
                | What::Environment => command_name(i, here.projects),
                What::Change(c) => c.label.clone().unwrap_or_default(),
                What::ChangeChain(c) => c.label.clone().unwrap_or_default(),
                _ => continue,
            };
            if plain::same(command, &name) {
                matches.push(Runs::Item(at));
            }
        }
        let allowed = |c| remote_commands::allowed(here.projects, p, c, here.from);
        for c in p
            .commands
            .iter()
            .filter(|c| !c.deleted && (any || allowed(c)))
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
        let (me, project) = (here.me, &p.name);
        return Err(match &matches[..] {
            [target] => {
                targets.push(target.clone());
                continue;
            }
            [] if any => format!(
                "{me} has no “{command}” in “{project}”. Take a name or id from GET \
                 /v1/groups?computer=<its name or id>, or put the item adding it before groups."
            ),
            [] => "Move a command or chain offered to this computer by name or id, or put the \
                   item adding it before groups."
                .into(),
            _ => format!(
                "{me} has more than one “{command}” in “{project}”. Give the id of the one to move."
            ),
        });
    }
    let plan = Plan {
        edits: edits.to_vec(),
        targets,
    };
    let fits = plan.preview(p, here.from, earlier, here.orders.get(&p.id));
    match fits {
        Ok(_) => Ok(plan),
        // Nor which groups are here, by which edit fails and why.
        Err(super::Unfit::Edit(_)) if !any => Err(format!(
            "These edits don't fit the groups {} has in “{}”, which it tells only a computer that \
             has the project too. Create a group with another name and move commands to that one.",
            here.me, p.name
        )),
        Err(why) => Err(why.for_program()),
    }
}
