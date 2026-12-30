//! Chains in the control API: how one that a paired computer runs is
//! listed, and how a program writes one that it proposes. Both name the
//! same things alike, so the list shows a program what to write.

use super::commands::input_listed;
use crate::chain::{Chain, Group, Item, Repeat, Shown, Step, Until, When, number};
use crate::proposals::Named;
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
            Item::Step(s) => json!({
                "run": s.command.label,
                "command": s.command.line,
                "description": s.command.description,
            }),
            Item::Group(g) => json!({
                "group": g.name,
                "steps": listed(&g.steps, &number),
            }),
        };
        if let Item::Step(s) = item {
            super::commands::hide_script(&mut entry, &s.command.line);
            // Only a step that isn't of the chain's own project has one.
            if let Some(project) = &s.command.project {
                entry["project"] = json!(project);
            }
        }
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
    match (sent.run, sent.group, sent.steps) {
        (Some(run), None, None) if !run.trim().is_empty() => Ok(Item::Step(Step {
            command: Named {
                name: run.trim().to_string(),
                project,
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
            "Step {number} of the chain needs either the command it runs, by name or id, in \
             \"run\", or, for a group, the steps in it in \"steps\"."
        )),
    }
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
