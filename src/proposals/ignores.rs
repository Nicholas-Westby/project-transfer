//! Proposed edits to what a project adds to this computer's ignore list
//! (`ProjectIgnores`). The rules in Settings, which go for every project,
//! are its user's alone, and so is Always include: a proposal can leave
//! files out of this project's transfers and take back that a rule of the
//! project's own does, and touches nothing else.

use super::{Item, What, text};
use crate::ignore_rules::{self, Conditional, IgnoreSpec, Matcher, ProjectIgnores};
use crate::model::{InstanceSettings, Project};
use serde::{Deserialize, Serialize};

/// The most rules one item names: as many as a person reads through.
pub const MAX_RULES: usize = 40;
const MAX_RULE_CHARS: usize = 200;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct IgnoreEdit {
    #[serde(default)]
    pub add: ProjectIgnores,
    #[serde(default)]
    pub remove: ProjectIgnores,
}

/// What a computer tells of its rules for one project, for a program to
/// propose edits of them: they go with every transfer it starts anyway.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Told {
    /// The project's own, which a proposal can add to and take from.
    pub own: ProjectIgnores,
    /// The ones in Settings, which go for every project.
    pub everywhere: IgnoreSpec,
}

impl Told {
    /// Another computer's rules, each as one line that hides nothing.
    pub(crate) fn made_plain(&mut self) {
        let IgnoreSpec {
            patterns,
            conditional,
            always_include,
            ..
        } = &mut self.everywhere;
        let (own, more) = (&mut self.own.patterns, &mut self.own.conditional);
        let plain = own.iter_mut().chain(patterns).chain(always_include);
        let both = more.iter_mut().chain(conditional);
        let both = both.flat_map(|r| [&mut r.pattern, &mut r.alongside]);
        plain.chain(both).for_each(|p| *p = crate::plain::line(p));
    }
}

/// What an edit does to a rule, as the list is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Adds,
    Removes,
    /// The project's list has it.
    HasIt,
    /// The list in Settings has it, so that adding it here changes nothing
    /// for as long as that one stays.
    Everywhere,
    /// There is no such rule on the project's list to remove.
    NotThere,
}

impl Does {
    /// Whether accepting it changes the project's list.
    pub fn changes(self) -> bool {
        matches!(self, Does::Adds | Does::Removes)
    }
}

pub struct Review {
    pub hash: String,
    /// What each rule of the edit does, in one order for as long as the
    /// edit stands: the ones it adds, then the ones it removes.
    pub lines: Vec<(Does, String)>,
    /// The project's rules as accepting makes them.
    pub list: ProjectIgnores,
    /// Whether that differs from what they are.
    changes: bool,
}

impl Review {
    /// Why there is nothing to accept, if so.
    pub fn nothing(&self) -> Option<String> {
        let may = |(does, _): &(Does, String)| does.changes();
        match (self.changes, self.lines.iter().any(may)) {
            (true, _) => None,
            (false, true) => Some("Tick at least one of the rules, or reject them.".into()),
            (false, false) => Some("The ignore rules are like this already. Reject them.".into()),
        }
    }
}

/// "`bin/` alongside `*.csproj`", as the window says a rule, without the
/// ticks.
pub fn said(rule: &Conditional) -> String {
    format!("{} alongside {}", rule.pattern, rule.alongside)
}

/// Each rule of `list`, the ones without a condition first.
fn each(list: &ProjectIgnores) -> impl Iterator<Item = String> {
    let plain = list.patterns.iter().cloned();
    plain.chain(list.conditional.iter().map(said))
}

/// What is wrong with an edit's rules, for the program that sent them.
pub(super) fn words(edit: &IgnoreEdit) -> Option<String> {
    let rules = edit.add.len() + edit.remove.len();
    if rules == 0 {
        return Some("It changes nothing. Give rules to \"add\" or \"remove\".".into());
    }
    if rules > MAX_RULES {
        return Some(format!("One item names at most {MAX_RULES} ignore rules."));
    }
    for list in [&edit.add, &edit.remove] {
        let conditional = list.conditional.iter();
        let both = conditional.flat_map(|c| [&c.pattern, &c.alongside]);
        for pattern in list.patterns.iter().chain(both) {
            if pattern.chars().count() > MAX_RULE_CHARS {
                return Some(format!(
                    "An ignore pattern has at most {MAX_RULE_CHARS} characters."
                ));
            }
            if let Some(why) = text::one_line(pattern, "An ignore pattern") {
                return Some(why);
            }
            if ignore_rules::trim(pattern) != pattern {
                return Some(format!("Leave out the spaces around `{}`.", pattern.trim()));
            }
        }
        for pattern in &list.patterns {
            if pattern.is_empty() || pattern.starts_with(['!', '#']) {
                return Some(
                    "An ignore pattern names what to leave out, such as `coverage/` or `*.log`. \
                     It can't start with ! or #."
                        .into(),
                );
            }
        }
        let spec = IgnoreSpec {
            patterns: list.patterns.clone(),
            conditional: list.conditional.clone(),
            ..Default::default()
        };
        if let Err(e) = Matcher::new(&spec) {
            return Some(format!("{e:#}."));
        }
    }
    let both = each(&edit.add).find(|rule| each(&edit.remove).any(|r| r == *rule));
    both.map(|rule| format!("It adds and removes `{rule}`. Keep one of the two."))
}

/// What the edits of `item` make of the rules `p` has in `settings`, but
/// for the lines at `without`, which its user leaves out. The hash says
/// nothing of those: they are part of the decision, and not of what it is
/// about.
pub fn review(
    p: &Project,
    item: &Item,
    without: &[usize],
    settings: &InstanceSettings,
) -> Result<Review, String> {
    let What::Ignores(edit) = &item.what else {
        return Err("No ignore rules.".into());
    };
    let saved = settings.project_ignores.get(&p.id);
    let was = saved.cloned().unwrap_or_default();
    let everywhere = IgnoreSpec::from_settings(settings);
    let mut list = was.clone();
    let mut lines = Vec::new();
    // Tells what the rule does, and whether to do it.
    let mut line = |does: Does, rule: String| {
        lines.push((does, rule));
        does.changes() && !without.contains(&(lines.len() - 1))
    };
    let adds = |here: bool, everywhere: bool| match (here, everywhere) {
        (true, _) => Does::HasIt,
        (_, true) => Does::Everywhere,
        _ => Does::Adds,
    };
    let removes = |here: bool| if here { Does::Removes } else { Does::NotThere };
    let has = |list: &[String], it: &str| list.iter().any(|p| ignore_rules::alike(p, it));
    let has_rule = |list: &[Conditional], it: &Conditional| list.iter().any(|r| r.alike(it));
    for pattern in &edit.add.patterns {
        let there = has(&everywhere.patterns, pattern);
        if line(adds(has(&list.patterns, pattern), there), pattern.clone()) {
            list.patterns.push(pattern.clone());
        }
    }
    for rule in &edit.add.conditional {
        let there = has_rule(&everywhere.conditional, rule);
        if line(adds(has_rule(&list.conditional, rule), there), said(rule)) {
            list.conditional.push(rule.clone());
        }
    }
    for pattern in &edit.remove.patterns {
        if line(removes(has(&list.patterns, pattern)), pattern.clone()) {
            list.patterns.retain(|p| !ignore_rules::alike(p, pattern));
        }
    }
    for rule in &edit.remove.conditional {
        if line(removes(has_rule(&list.conditional, rule)), said(rule)) {
            list.conditional.retain(|r| !r.alike(rule));
        }
    }
    let shown = (p.id, &p.name, edit, &was, &everywhere);
    let bytes = serde_json::to_vec(&shown).map_err(|e| e.to_string())?;
    let mut spec = everywhere;
    spec.patterns.extend_from_slice(&list.patterns);
    spec.conditional.extend_from_slice(&list.conditional);
    Matcher::new(&spec).map_err(|e| format!("{e:#}. Reject it."))?;
    Ok(Review {
        hash: blake3::hash(&bytes).to_hex().to_string(),
        lines,
        changes: list != was,
        list,
    })
}

#[cfg(test)]
#[path = "ignores_tests.rs"]
mod tests;
