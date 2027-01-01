//! A proposed project, or changes to one, in its sheet. No proposal names a
//! folder: this computer's user chooses it, and it stays in the window until
//! they accept.

use super::item::Asked;
use super::parts::{description, part};
use super::seen::Seen;
use crate::core::folder_problem;
use crate::model::{Peer, Project, ProjectId};
use crate::proposals::{Item, ProjectEdit, What};
use crate::remote_commands::{may_pull, may_push};
use crate::ui::{focus, new_project, rows, widgets};
use egui::Ui;
use std::path::PathBuf;

/// The folder its user chose for a proposed project.
#[derive(Clone)]
pub struct Chosen {
    pub path: PathBuf,
    /// Why the project can't have it.
    pub problem: Option<String>,
    /// What an Accept had come back with before they chose this one.
    past: Option<String>,
}

impl Chosen {
    /// Whether `problem`, which an Accept came back with, is of a folder
    /// that was chosen before this one.
    pub fn answers(&self, problem: &str) -> bool {
        self.past.as_deref() == Some(problem)
    }
}

/// Which paired computers get at the files of `project` as soon as it has
/// the folder, and with no further question. One that is new here goes by
/// what they may do with every project. Accepted beside the folder, Pull files
/// or Push files of the same proposal cover it too.
fn reached_by(a: &Asked, project: ProjectId) -> Option<String> {
    let all = &a.s.projects;
    let offered = |p: &Peer, what: What| {
        let same = |i: &Item| i.project == project && i.state.waiting() && i.what == what;
        p.id == a.from && a.of.items.iter().any(same)
    };
    let pulls = |p: &Peer| {
        p.allows.may_pull_from_me || may_pull(all, project, p.id) || offered(p, What::PullFiles)
    };
    let pushes = |p: &Peer| {
        p.allows.may_push_to_me || may_push(all, project, p.id) || offered(p, What::PushFiles)
    };
    let names = |may: &dyn Fn(&Peer) -> bool| {
        let peers = a.s.peers.iter().map(|v| &v.peer);
        let all: Vec<&str> = peers.filter(|p| may(p)).map(|p| &*p.name).collect();
        match all.split_last() {
            None => None,
            Some((one, [])) => Some(one.to_string()),
            Some((last, rest)) => Some(format!("{} and {last}", rest.join(", "))),
        }
    };
    let can = match (names(&pulls), names(&pushes)) {
        (None, None) => return None,
        (Some(pull), None) => format!("{pull} can copy the files in it from here"),
        (None, Some(push)) => format!("{push} can replace and delete the files in it"),
        (Some(pull), Some(push)) if pull == push => {
            format!("{pull} can copy the files in it from here, and replace and delete them")
        }
        (Some(pull), Some(push)) => format!(
            "{pull} can copy the files in it from here, and {push} can replace and delete them"
        ),
    };
    Some(format!("Once you accept, {can}."))
}

/// Draws what `edit`, the item at `at`, would make or change of `before`,
/// the project it is to. Returns whether its user just chose a folder: what
/// the sheet shows is of none or another one then.
pub(super) fn show(
    ui: &mut Ui,
    a: &Asked,
    at: usize,
    (item, edit): (&Item, &ProjectEdit),
    before: Option<&Project>,
    seen: &mut Seen,
) -> bool {
    let is = before.map(|p| (&*p.name, &*p.description.text));
    let now = is.map(|(name, _)| name);
    part(
        ui,
        "Name",
        now,
        edit.name.as_deref().or(now).unwrap_or_default(),
    );
    if let Some(text) = &edit.description {
        description(ui, a.from_name, is.map(|(_, text)| text), text);
    }
    if !edit.needs_folder() {
        return false;
    }
    let what = match edit.create {
        true => "Folder on this computer",
        false => "Folder to add, on this computer",
    };
    widgets::next_label(ui, what);
    let key = (a.id, at);
    let mut words = "Choose project folder…";
    if let Some(chosen) = seen.folders.get(&key) {
        ui.label(widgets::mono(widgets::display_path(&chosen.path)));
        new_project::also_used(ui, &a.s.projects, &chosen.path);
        words = "Choose another folder…";
    }
    // The folder that comes to show above it leaves the keyboard on it.
    let choose = focus::keep(ui, "choose a folder", |ui| ui.button(words).clicked());
    if let Some(who) = reached_by(a, item.project) {
        widgets::caution(ui, &who);
    }
    let title = "Choose a folder for the proposed project";
    let Some(path) = choose.then(|| a.picker.pick_folder(title)).flatten() else {
        return false;
    };
    let chosen = Chosen {
        problem: folder_problem(&a.s.projects, &path, item.project),
        past: item.problem.clone(),
        path,
    };
    seen.folders.insert(key, chosen);
    rows::again(ui.ctx(), "a folder was chosen for a proposed project");
    true
}
