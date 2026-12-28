//! What "Find anything" finds. Nothing in it copies, runs or deletes
//! by itself: a hit shows the place where that is done, with what asks
//! first there, as a typo and Enter must not start a push.

use super::settings;
use super::widgets::display_path;
use crate::core::UiState;
use crate::model::project_groups::{MAIN, ProjectGroups};
use crate::model::{FolderId, ProjectId};
use crate::plain::fold;
use uuid::Uuid;

/// How many show at once.
pub const SHOWN: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub enum Goes {
    Home,
    Project(ProjectId),
    /// A command of a project, by its name, which the search there finds.
    Command(ProjectId, String),
    RemoteCommands,
    Reveal(ProjectId, FolderId),
    Group(Option<Uuid>),
    ManageGroups,
    NewProject,
    Setting(String),
    Settings,
    Scratchpad,
    Inbox,
    Computers,
    Help,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub title: String,
    pub detail: String,
    pub goes: Goes,
    /// Other words that find it, in lower case.
    also: String,
}

fn hit(title: impl Into<String>, detail: impl Into<String>, goes: Goes) -> Hit {
    Hit {
        title: title.into(),
        detail: detail.into(),
        goes,
        also: String::new(),
    }
}

/// Everything there is to find, the likeliest first.
fn all(s: &UiState, groups: &ProjectGroups) -> Vec<Hit> {
    let mut v = vec![hit("Home", "How every project stands", Goes::Home)];
    let group = |id| groups.get(id).map_or(MAIN, |g| g.name.as_str());
    let of = |p| groups.of(p).map_or(MAIN, group);
    let mut projects: Vec<_> = s.projects.iter().collect();
    projects.sort_by_key(|p| p.name.to_lowercase());
    for p in &projects {
        let place = format!("Project in {}", of(p.id));
        v.push(hit(&p.name, place, Goes::Project(p.id)));
    }
    for p in &projects {
        let command = |label: &str, whose: &str| {
            let detail = format!("Command{whose} in {}, opens the project", p.name);
            hit(label, detail, Goes::Command(p.id, label.to_string()))
        };
        v.extend(p.commands.iter().map(|c| command(&c.label, "")));
        if let Some((peer, theirs)) = super::remote_rows::for_project(s, p.id) {
            let whose = format!(" on {}", peer.peer.name);
            v.extend(theirs.iter().map(|c| command(&c.label, &whose)));
        }
    }
    let peer = s.selected_peer.and_then(|id| s.peer(id));
    for p in &projects {
        if let Some(peer) = peer {
            let detail = "Opens the project";
            let to = format!("Push {} to {}", p.name, peer.peer.name);
            let from = format!("Pull {} from {}", p.name, peer.peer.name);
            v.push(hit(to, detail, Goes::Project(p.id)));
            v.push(hit(from, detail, Goes::Project(p.id)));
        }
        for f in &p.folders {
            if let Some(path) = &f.local_path {
                let words = super::project_menu::reveal_words(Some(&f.name));
                let detail = format!("{}, {}", p.name, display_path(path));
                v.push(hit(words, detail, Goes::Reveal(p.id, f.id)));
            }
        }
    }
    let count = |id| s.projects.iter().filter(|p| groups.of(p.id) == id).count();
    let named = groups.groups.iter().map(|g| (Some(g.id), g.name.as_str()));
    for (id, name) in std::iter::once((None, MAIN)).chain(named) {
        let detail = format!("Project group, {} in it", count(id));
        v.push(hit(name, detail, Goes::Group(id)));
    }
    if super::remote_rows::offered(s).is_some() {
        let detail = "What the other computer runs for this one";
        v.push(hit("Remote commands", detail, Goes::RemoteCommands));
    }
    v.push(hit("New project", "Adds a folder", Goes::NewProject));
    v.push(hit(
        "Manage groups",
        "Rename, order and delete them",
        Goes::ManageGroups,
    ));
    v.push(hit(
        "Scratchpad",
        "Notes and files to send",
        Goes::Scratchpad,
    ));
    v.push(hit("Inbox", "What came from other computers", Goes::Inbox));
    v.push(hit(
        "Computers",
        "Pair one or change what it may do",
        Goes::Computers,
    ));
    v.push(hit("Settings", "All settings", Goes::Settings));
    for (title, heading, also) in settings::titles() {
        let mut h = hit(
            title,
            format!("Setting, {heading}"),
            Goes::Setting(title.to_string()),
        );
        h.also = also;
        v.push(h);
    }
    v.push(hit("Help", "How it all works", Goes::Help));
    v
}

/// How well `h` answers `query`, which is folded: less is better.
fn rank(h: &Hit, query: &str) -> Option<u8> {
    let title = fold(&h.title);
    if title == query {
        return Some(0);
    }
    if title.starts_with(query) {
        return Some(1);
    }
    let starts = |w: &str| {
        title
            .split(|c: char| !c.is_alphanumeric())
            .any(|t| t.starts_with(w))
    };
    if query.split_whitespace().all(starts) {
        return Some(2);
    }
    let whole = format!("{title} {} {}", fold(&h.detail), h.also);
    let held = query.split_whitespace().all(|w| whole.contains(w));
    held.then_some(if title.contains(query) { 3 } else { 4 })
}

/// The hits for `query`, best first, and how many more there are.
pub fn find(s: &UiState, groups: &ProjectGroups, query: &str) -> (Vec<Hit>, usize) {
    let query = fold(query.trim());
    let mut found: Vec<(u8, Hit)> = all(s, groups)
        .into_iter()
        .filter_map(|h| Some((rank(&h, &query)?, h)))
        .collect();
    // Stable, so that equals keep their order.
    found.sort_by_key(|(rank, _)| *rank);
    let more = found.len().saturating_sub(SHOWN);
    let first = found.into_iter().take(SHOWN).map(|(_, h)| h);
    (first.collect(), more)
}
