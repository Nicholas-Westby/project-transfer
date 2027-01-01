//! The checks of `check` that look at what is on this computer: the
//! project, the command a change is to, the names taken and the types of
//! input there are.

use super::chars::alike;
use super::check::Here;
use super::text::{tidy_label, tidy_line};
use super::types::{resolve, type_names};
use super::{Change, Item, NewCommand, What, after};
use crate::command_inputs;
use crate::command_text::CommandText;
use crate::input_types::{self, TypedInput};
use crate::model::{Command, CommandId, Project};
use crate::remote_commands::{self, PULL_FILES_LABEL, PUSH_FILES_LABEL};

pub(super) fn new(
    p: &Project,
    label: &str,
    line: &str,
    description: &str,
    inputs: &[(String, String)],
    here: &Here,
    earlier: &[Item],
) -> Result<NewCommand, String> {
    let label = &tidy_label(label);
    let line = tidy_line(line);
    free_name(p, label, None, here, earlier)?;
    let types = typed(inputs, &[], &line, here)?;
    Ok(NewCommand {
        label: label.to_string(),
        line,
        description: description.trim().to_string(),
        types,
    })
}

/// The new parts a change gives, as sent.
pub(super) struct Wanted<'a> {
    pub label: Option<&'a str>,
    pub line: Option<&'a str>,
    pub description: Option<&'a str>,
    pub inputs: &'a [(String, String)],
    /// Its options change the command too (`Options::tightens`).
    pub stricter: bool,
}

pub(super) fn change(
    p: &Project,
    c: &Command,
    wanted: &Wanted,
    here: &Here,
    earlier: &[Item],
) -> Result<Change, String> {
    let before = c.text();
    let line = wanted.line.map(tidy_line);
    let new_line = line.clone().unwrap_or_else(|| before.line.clone());
    let types = typed(wanted.inputs, &before.types, &new_line, here)?;
    let change = Change {
        command: c.id,
        label: wanted.label.map(tidy_label),
        line,
        description: wanted.description.map(|d| d.trim().to_string()),
        types: given(wanted.inputs, &types),
    };
    let now = after(&before, &change);
    if same(&now, &before) && !wanted.stricter {
        return Err(format!(
            "It changes nothing: `{}` is like that already.",
            before.label
        ));
    }
    if now.label != before.label {
        free_name(p, &now.label, Some(c), here, earlier)?;
    }
    Ok(change)
}

fn same(a: &CommandText, b: &CommandText) -> bool {
    (&a.label, &a.line, &a.description, &a.types) == (&b.label, &b.line, &b.description, &b.types)
}

/// Of the types `typed` worked out, those of the inputs `inputs` names.
fn given(inputs: &[(String, String)], types: &[TypedInput]) -> Vec<TypedInput> {
    let named = |t: &&TypedInput| inputs.iter().any(|(var, _)| *var == t.var);
    let mut out: Vec<TypedInput> = types.iter().filter(named).cloned().collect();
    // Any text is what an input is without a type, which `for_line` drops.
    for (var, _) in inputs {
        if !out.iter().any(|t| t.var == *var) {
            out.push(TypedInput {
                var: var.clone(),
                kind: input_types::InputType::builtin(input_types::TEXT),
            });
        }
    }
    out
}

/// The types `line` keeps once the inputs in `inputs` get the types they
/// name, as this computer's own, beside those `kept` gives the others.
fn typed(
    inputs: &[(String, String)],
    kept: &[TypedInput],
    line: &str,
    here: &Here,
) -> Result<Vec<TypedInput>, String> {
    let asked: Vec<String> = command_inputs::inputs(line)
        .into_iter()
        .map(|i| i.var)
        .collect();
    let mut types: Vec<TypedInput> = Vec::new();
    for (var, name) in inputs {
        if !asked.contains(var) {
            let takes = match asked.is_empty() {
                true => "It has none.".to_string(),
                false => format!("Its inputs: {}.", asked.join(", ")),
            };
            return Err(format!(
                "{var} isn't an input of the command's text. {takes}"
            ));
        }
        if types.iter().any(|t| t.var == *var) {
            return Err(format!("{var} is given a type twice. Give it one."));
        }
        let Some(kind) = resolve(name, here.custom) else {
            return Err(format!(
                "{} has no type of input called `{}`, which {var} is given. The types there: {}",
                here.me,
                name.trim(),
                type_names(here.custom)
            ));
        };
        types.push(TypedInput {
            var: var.clone(),
            kind,
        });
    }
    let named = |k: &&TypedInput| !types.iter().any(|t| t.var == k.var);
    let mut all: Vec<TypedInput> = kept.iter().filter(named).cloned().collect();
    all.extend(types);
    let all = input_types::for_line(&all, line);
    if let Some(why) = input_types::unfit(&all, line) {
        return Err(why);
    }
    Ok(all)
}

/// The command or the chain a change is to: one `here.from` may run.
pub(super) fn ran_for<'p>(
    p: &'p Project,
    id: CommandId,
    here: &Here,
) -> Result<&'p Command, String> {
    let found = p.commands.iter().find(|c| c.id == id && !c.deleted);
    let runs = found.filter(|c| {
        remote_commands::allowed(here.projects, p, c, here.from)
            && remote_commands::builtin(c).is_none()
    });
    runs.ok_or_else(|| {
        format!(
            "{} doesn't run that command for this computer, so it takes no change to it. \
             Propose a new command instead.",
            here.me
        )
    })
}

pub(super) fn available(label: &str) -> Result<(), String> {
    use crate::backup::Operation::{Backup, Restore};
    for builtin in [
        PULL_FILES_LABEL,
        PUSH_FILES_LABEL,
        remote_commands::TRANSFER_STATUS_LABEL,
        remote_commands::COMPARE_PROJECT_LABEL,
        remote_commands::ENVIRONMENT_LABEL,
        remote_commands::CONTINUOUS_PUSH_LABEL,
        remote_commands::CONTINUOUS_PULL_LABEL,
        Backup.label(),
        Restore.label(),
    ] {
        if alike(label, builtin) {
            return Err(format!(
                "`{builtin}` is the name of a command the app has built in. Choose another name."
            ));
        }
    }
    Ok(())
}

/// Whether a command, or an earlier item, has a name in `p` that reads
/// like `label` already (`alike`). The control API finds a command by its
/// name, and a person tells commands apart by theirs, so no two of one
/// project may read alike. Nor may one read like Pull files, which the app
/// has built in, or like another project's command in a chain (`set_off`).
pub(super) fn free_name(
    p: &Project,
    label: &str,
    itself: Option<&Command>,
    here: &Here,
    earlier: &[Item],
) -> Result<(), String> {
    available(label)?;
    set_off(label)?;
    let taken = p
        .commands
        .iter()
        .filter(|c| !c.deleted && itself.is_none_or(|i| i.id != c.id))
        .find(|c| alike(&c.label, label));
    let proposed = earlier
        .iter()
        .filter(|e| e.project == p.id)
        .find_map(|e| named(e).filter(|n| alike(n, label)));
    if let Some(c) = taken {
        // Only a command that runs for it is the other computer's to change.
        let its = remote_commands::allowed(here.projects, p, c, here.from)
            && remote_commands::builtin(c).is_none();
        let or = if its {
            ", or propose a change to that command"
        } else {
            ""
        };
        let reads = match c.label == label {
            true => String::new(),
            false => format!(", which reads like `{label}`"),
        };
        return Err(format!(
            "`{}` on {} has a command named `{}` already{reads}. Choose another name{or}.",
            p.name, here.me, c.label
        ));
    }
    if let Some(other) = proposed {
        return Err(format!(
            "Another item of the proposal names a command `{other}` in `{}` already. Give \
             each a name of its own that reads unlike the others.",
            p.name
        ));
    }
    Ok(())
}

/// Refuses `label`, the name of a command or a project, for a dot in it
/// that stands alone. The app sets its own words off from a name by such a
/// dot, as a chain does with the project of a step (`chain::titled`), so a
/// command named `Format · tools` would pass for one of `tools`. Whether
/// that project is here makes no difference: a program that tried names
/// could otherwise tell which ones are.
pub(super) fn set_off(label: &str) -> Result<(), String> {
    match label.split_whitespace().find(|word| alike(word, "·")) {
        None => Ok(()),
        Some(dot) => Err(format!(
            "The name has `{dot}` between spaces, as the app shows what it adds to a name, such as \
             the project of a step in a chain. Choose a name without it."
        )),
    }
}

/// The name an item gives a command, if it gives one.
fn named(item: &Item) -> Option<&str> {
    match &item.what {
        What::New(n) => Some(&n.label),
        What::NewChain(n) => Some(&n.label),
        What::Change(c) => c.label.as_deref(),
        What::ChangeChain(c) => c.label.as_deref(),
        What::PullFiles
        | What::PushFiles
        | What::Environment
        | What::Delete { .. }
        | What::Groups(_)
        | What::Project(_)
        | What::Ignores(_) => None,
    }
}

pub(super) fn changes(item: &Item) -> Option<CommandId> {
    match &item.what {
        What::Change(c) => Some(c.command),
        What::ChangeChain(c) => Some(c.command),
        What::Delete { command, .. } => Some(*command),
        _ => None,
    }
}

/// `what`, which asks for a built-in command that `p` doesn't have yet.
pub(super) fn offer(p: &Project, me: &str, earlier: &[Item], what: What) -> Result<What, String> {
    let Some((kind, label)) = what.built_in() else {
        return Ok(what);
    };
    let verb = match what {
        What::PushFiles => "push",
        What::PullFiles => "pull",
        _ => "run it",
    };
    if p.commands
        .iter()
        .any(|c| !c.deleted && remote_commands::builtin(c) == Some(kind))
    {
        return Err(format!(
            "`{}` has {label} on {me} already, and who may {verb} is its user's to say. Ask them to tick this computer for it.",
            p.name
        ));
    }
    if earlier.iter().any(|e| e.project == p.id && e.what == what) {
        return Err(format!(
            "Another item of the proposal asks for {label} for that project already."
        ));
    }
    Ok(what)
}
