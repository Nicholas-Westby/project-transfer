//! Proposals with options and with ignore rules, for the window's tests
//! and screens.

use super::proposals::{ONE, change_one, garden, new_one, proposal, waits};
use project_transfer::core::UiState;
use project_transfer::ignore_rules::{Conditional, ProjectIgnores};
use project_transfer::model::groups::Group;
use project_transfer::proposals::{IgnoreEdit, Options, What};
use std::num::NonZeroU32;

/// Tag release with every option, for a group that isn't there in one
/// that is. Its script names a shared secret.
pub fn with_options(s: &mut UiState) {
    new_one(s);
    let build = Group {
        name: "Build".into(),
        ..Group::default()
    };
    let order = s.me.command_order.entry(garden()).or_default();
    order.groups.push(build);
    s.secrets = vec![super::secrets::token()];
    let item = &mut s.proposals[0].items[0];
    item.options = Options {
        approval: true,
        every_s: NonZeroU32::new(300),
        hidden: true,
        no_direct: false,
        group: "Build > Release".into(),
    };
    let What::New(n) = &mut item.what else {
        unreachable!()
    };
    n.line
        .push_str("\ngh release create --token \"$GITHUB_TOKEN\"");
}

/// The change to Deploy preview, which makes it stricter too.
pub fn stricter(s: &mut UiState) {
    change_one(s);
    s.proposals[0].items[0].options = Options {
        approval: true,
        every_s: NonZeroU32::new(60),
        hidden: true,
        ..Options::default()
    };
}

fn rules(plain: &[&str], conditional: &[(&str, &str)]) -> ProjectIgnores {
    ProjectIgnores {
        patterns: plain.iter().map(|p| p.to_string()).collect(),
        conditional: conditional
            .iter()
            .map(|(p, a)| Conditional::new(p, a))
            .collect(),
    }
}

/// Ignore rules for garden-planner: two new ones, one that starts with a
/// folder's name, two it has already, and one of the project's to remove.
pub fn ignore_rules(s: &mut UiState) {
    let own = rules(&["*.bak", "drafts/"], &[]);
    s.me.project_ignores.insert(garden(), own);
    let edit = IgnoreEdit {
        add: rules(
            &["coverage/", "app/reports/", "node_modules/", "*.bak"],
            &[("generated/", "*.proto")],
        ),
        remove: rules(&["drafts/"], &[]),
    };
    let why = "Coverage reports are made anew on each computer.";
    let item = waits(What::Ignores(edit), why);
    s.proposals.push(proposal(ONE, vec![item]));
}
