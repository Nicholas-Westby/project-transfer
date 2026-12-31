//! Chains in the control API: how one that a paired computer runs is
//! listed, and how a program writes one that it proposes. Both name the
//! same things alike, so the list shows a program what to write.

use super::commands::input_listed;
use crate::chain::{Chain, Group, Item, Repeat, Shown, Step, Task, Until, When, number};
use crate::proposals::{Named, NamedTask};
use serde::Deserialize;
use serde_json::{Value, json};

/// The steps of a chain, as a program reads them.
pub fn steps_listed(chain: &Chain<Shown>) -> Value {
    listed(&chain.steps, "")
}

fn listed(items: &[Item<Shown>], within: &str) -> Value {
    let each = items.iter().enumerate().map(|(n, item)| {
        let number = number(within, n);
        let mut entry = match item {
            Item::Step(s) => step_listed(&s.command),
            Item::Group(g) => json!({
                "group": g.name,
                "steps": listed(&g.steps, &number),
            }),
        };
        // The first one always runs.
        if n > 0 {
            entry["if"] = json!(item.when().word());
        }
        if let Some(r) = item.repeat() {
            entry["repeat"] = json!({
                "until": r.until.word(),
                "times": r.times,
                "wait_seconds": r.wait_s,
            });
        }
        entry["step"] = json!(number);
        entry
    });
    Value::Array(each.collect())
}

fn step_listed(c: &Shown) -> Value {
    if let Some(b) = &c.built_in {
        let mut entry = json!({ "built_in": b.task.word(), "description": c.line });
        if let Some(with) = &b.with {
            entry["computer"] = json!(with.name);
        }
        if b.over {
            entry["replace_changes"] = json!(true);
        }
        return entry;
    }
    let mut entry = json!({
        "run": c.label,
        "command": c.line,
        "description": c.description,
    });
    super::commands::hide_script(&mut entry, &c.line);
    // Only a step that isn't of the chain's own project has one.
    if let Some(project) = &c.project {
        entry["project"] = json!(project);
    }
    entry
}

/// What every step of a chain asks for, each input by the name a run gives
/// it, with its step.
pub fn inputs_listed(chain: &Chain<Shown>) -> Vec<Value> {
    let each = chain.inputs().into_iter().map(|i| {
        let mut input = input_listed(&i.key(), &i.input.label, &i.kind);
        input["step"] = json!(i.step);
        input
    });
    each.collect()
}

/// A step as a program writes it. Unknown fields are refused, so a
/// misspelt one is said, not ignored.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SentStep {
    #[serde(default)]
    run: Option<String>,
    /// Of the command in `run`, where that isn't of the chain's own.
    #[serde(default)]
    project: Option<String>,
    /// In place of `run`, for a step that the app does itself.
    #[serde(default)]
    built_in: Option<String>,
    /// Whom that is with, where it isn't this computer.
    #[serde(default)]
    computer: Option<String>,
    #[serde(default)]
    replace_changes: Option<bool>,
    #[serde(default)]
    group: Option<String>,
    #[serde(default)]
    steps: Option<Vec<Value>>,
    #[serde(default, rename = "if")]
    when: Option<String>,
    #[serde(default)]
    repeat: Option<SentRepeat>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SentRepeat {
    until: String,
    times: u32,
    #[serde(default)]
    wait_seconds: u32,
}

/// The chain a program wrote, each step with the name it gives its
/// command, or what is wrong with it. Whether such a chain may be is for
/// `proposals` to say.
pub fn read(given: &Value) -> Result<Chain<Named>, String> {
    let Some(steps) = given.as_array() else {
        return Err(
            "\"chain\" is a list of steps, such as [{\"run\": \"Build\"}, {\"run\": \"Test\"}]."
                .into(),
        );
    };
    let steps = read_steps(steps, "")?;
    Ok(Chain { steps })
}

fn read_steps(given: &[Value], within: &str) -> Result<Vec<Item<Named>>, String> {
    let each = given.iter().enumerate();
    each.map(|(n, step)| read_step(step, n, &number(within, n)))
        .collect()
}

fn read_step(given: &Value, n: usize, number: &str) -> Result<Item<Named>, String> {
    let sent = SentStep::deserialize(given)
        .map_err(|e| format!("Step {number} of the chain isn't what a step takes: {e}."))?;
    let when = match sent.when {
        None if n == 0 => When::Always,
        None => When::AllPassed,
        Some(_) if n == 0 => {
            return Err(format!(
                "Step {number} of the chain is the first of its steps, which always runs. \
                 Leave out its \"if\"."
            ));
        }
        Some(word) => one_of(&When::ALL, When::word, &word)
            .map_err(|all| format!("The \"if\" of step {number} of the chain is one of {all}."))?,
    };
    let repeat = match sent.repeat {
        None => None,
        Some(r) => Some(Repeat {
            until: one_of(&Until::ALL, Until::word, &r.until).map_err(|all| {
                format!("The \"until\" of step {number} of the chain is one of {all}.")
            })?,
            times: r.times,
            wait_s: r.wait_seconds,
        }),
    };
    let project = sent.project.map(|p| p.trim().to_string());
    if project.as_ref().is_some_and(|p| p.is_empty()) {
        return Err(format!(
            "The \"project\" of step {number} of the chain is empty. Give the name or id of the \
             project its command is of, or leave it out for the chain's own."
        ));
    }
    if let Some(word) = &sent.built_in {
        let other = project.is_some() || sent.run.is_some();
        if other || sent.group.is_some() || sent.steps.is_some() {
            return Err(format!(
                "Step {number} of the chain has a \"built_in\", so it takes no \"run\", \
                 \"project\", \"group\" or \"steps\"."
            ));
        }
        let asked = built_in(word, sent.computer, sent.replace_changes, number)?;
        return Ok(Item::Step(Step {
            command: asked.into(),
            when,
            repeat,
        }));
    }
    if sent.computer.is_some() || sent.replace_changes.is_some() {
        return Err(format!(
            "Only a step with a \"built_in\" takes \"computer\" or \"replace_changes\", and step \
             {number} of the chain has none."
        ));
    }
    match (sent.run, sent.group, sent.steps) {
        (Some(run), None, None) if !run.trim().is_empty() => Ok(Item::Step(Step {
            command: Named {
                project,
                ..Named::from(run.trim())
            },
            when,
            repeat,
        })),
        (None, _, Some(_)) if project.is_some() => Err(format!(
            "Step {number} of the chain is a group, which has no project. Give \"project\" to \
             the steps in it."
        )),
        (None, name, Some(steps)) => Ok(Item::Group(Group {
            name: name.unwrap_or_default().trim().to_string(),
            when,
            steps: read_steps(&steps, number)?,
            repeat,
        })),
        _ => Err(format!(
            "Step {number} of the chain needs the command it runs, by name or id, in \"run\", \
             what the app does itself in \"built_in\" or, for a group, the steps in it in \
             \"steps\"."
        )),
    }
}

fn built_in(
    word: &str,
    computer: Option<String>,
    over: Option<bool>,
    number: &str,
) -> Result<NamedTask, String> {
    let all = [&Task::WITH_A_COMPUTER[..], &Task::ALONE].concat();
    let task = one_of(&all, Task::word, word).map_err(|all| {
        format!("The \"built_in\" of step {number} of the chain is one of {all}.")
    })?;
    if over.is_some() && !task.copies() {
        return Err(format!(
            "Only push_files and pull_files take \"replace_changes\". Leave it out of step \
             {number} of the chain."
        ));
    }
    if computer.is_some() && !task.needs_computer() {
        return Err(format!(
            "Step {number} of the chain works on the computer that runs it alone. Leave out \
             \"computer\"."
        ));
    }
    let with = computer.map(|c| c.trim().to_string());
    Ok(NamedTask {
        task,
        with: with.filter(|c| !c.is_empty()),
        over: over.unwrap_or_default(),
    })
}

/// The one of `all` that `word` stands for, or all their words.
fn one_of<T: Copy>(all: &[T], name: impl Fn(T) -> &'static str, word: &str) -> Result<T, String> {
    let found = all.iter().find(|t| name(**t) == word.trim());
    found.copied().ok_or_else(|| {
        let names: Vec<String> = all.iter().map(|t| format!("\"{}\"", name(*t))).collect();
        let (last, rest) = names.split_last().expect("there are several");
        format!("{} or {last}", rest.join(", "))
    })
}

#[cfg(test)]
#[path = "chains_tests.rs"]
mod tests;
