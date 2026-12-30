//! What a computer that may change files here can do besides run a command
//! or a chain: both are only as fixed as the files they use. It is said
//! where its user ticks computers for one.

use super::widgets;
use crate::core::{PeerView, UiState, name_list};
use crate::model::{InstanceId, Project};
use crate::remote_commands;
use egui::Ui;

/// That a ticked computer which can change the files of the project can
/// change what it runs here: `what`, a command or a chain. A chain can run
/// commands of more than one of `projects`, its own first, and what holds
/// for its own files holds for theirs.
pub(super) fn push_cautions(
    ui: &mut Ui,
    s: &UiState,
    projects: &[&Project],
    ticked: &[InstanceId],
    what: &str,
) {
    let others = projects.iter().skip(1).map(|p| widgets::code(&p.name));
    let others: Vec<String> = others.collect();
    if let Some(caution) = by_permission(s, ticked, what, &others) {
        widgets::caution(ui, &caution);
    }
    for (n, p) in projects.iter().enumerate() {
        let may_push = |id: &InstanceId| remote_commands::may_push(&s.projects, p.id, *id);
        if ticked.iter().any(may_push) {
            let other = (n > 0).then_some(p.name.as_str());
            widgets::caution(ui, &by_push_files(other, what));
        }
    }
}

/// For the computers that may push any project. None when no ticked one
/// may.
fn by_permission(
    s: &UiState,
    ticked: &[InstanceId],
    what: &str,
    others: &[String],
) -> Option<String> {
    let may_push = |p: &&PeerView| ticked.contains(&p.peer.id) && p.peer.allows.may_push_to_me;
    let names = s.peers.iter().filter(may_push).map(|p| p.peer.name.clone());
    let names: Vec<String> = names.collect();
    let (they, their) = match names.len() {
        0 => return None,
        1 => ("it", "its"),
        _ => ("they", "their"),
    };
    let files = match others {
        [] => "this project's files".to_string(),
        _ => format!("the files of this project and of {}", name_list(others)),
    };
    Some(format!(
        "{} may push to this computer, so {they} can change {files} and, through them, what \
         this {what} does. To rule that out, turn off {their} pushes under Manage paired \
         computers.",
        name_list(&names)
    ))
}

/// For one that has Push files in the chain's or command's own project, or
/// in the `other` one that a chain runs a command of.
fn by_push_files(other: Option<&str>, what: &str) -> String {
    match other {
        None => "A ticked computer can also use Push files here. It can change scripts that run \
                 here for it. Review Push files to remove that permission."
            .into(),
        Some(name) => format!(
            "A ticked computer can also use Push files in {}. It can change scripts that this \
             {what} runs there for it. Review Push files in that project to remove that \
             permission.",
            widgets::code(name)
        ),
    }
}
