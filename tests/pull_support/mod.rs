//! What the tests of a program's pull share: a project on the host that
//! the sandbox may pull, and reading what came.
#![allow(dead_code)]

use crate::api_support::Api;
use crate::core_support::wait;
use crate::remote_support::{Pair, project};
use project_transfer::core::{Action, ActivityKind, AppCore};
use project_transfer::model::{InstanceId, ProjectId};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Garden on the host, with files, which the sandbox may pull.
pub fn garden(pair: &Pair, dh: &Path) -> (ProjectId, PathBuf) {
    let id = project(&pair.host, dh, "garden");
    let folder = dh.join("src").join("garden");
    std::fs::write(folder.join("plan.txt"), "beds").unwrap();
    std::fs::create_dir_all(folder.join("data")).unwrap();
    std::fs::write(folder.join("data").join("fetched.csv"), "1,2,3").unwrap();
    let_pull(pair, id);
    (id, folder)
}

/// The host lets the sandbox pull the files of its project `id`, and the
/// sandbox has heard of it.
pub fn let_pull(pair: &Pair, id: ProjectId) {
    pair.host
        .act(Action::LetPullFiles(id, vec![pair.sandbox_id]));
    pair.host.settle();
    hears_of_pull_files(&pair.sandbox, pair.host_id);
}

/// `core` selects `host` and waits to hear that it offers Pull files.
pub fn hears_of_pull_files(core: &AppCore, host: InstanceId) {
    core.act(Action::SelectPeer(host));
    wait(core, "the computer to hear of Pull files", |s| {
        let known = s.remote_commands.get(&host);
        known.is_some_and(|all| all.iter().any(|c| c.builtin.is_some()))
    });
}

/// The answer to a pull of the one project offered, which did all it
/// set out to do.
pub fn pull(api: &Api) -> Value {
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    answer
}

/// The host's name, as an answer's sentences have it.
pub fn host_name(pair: &Pair) -> String {
    pair.host.state().me.name.clone()
}

/// Each folder an answer's `pulled.folders`, or a list entry's `folders`,
/// names: its name and its place.
pub fn folders_of(folders: &Value) -> Vec<(String, PathBuf)> {
    let all = folders.as_array().unwrap().iter();
    all.map(|f| {
        let at = PathBuf::from(f["path"].as_str().unwrap());
        (f["name"].as_str().unwrap().to_string(), at)
    })
    .collect()
}

/// The activity strip's lines about pulls a program asked for, oldest
/// first, each with its kind.
pub fn strip(core: &AppCore) -> Vec<(ActivityKind, String)> {
    let s = core.state();
    let about = |text: &str| text.starts_with("A program on this computer");
    let lines = s.activity.iter().filter(|l| about(&l.text));
    lines.map(|l| (l.kind, l.text.clone())).collect()
}

/// A folder nothing can be made in or removed from, until this is
/// dropped: the temp folder around it has to be deletable afterwards,
/// also when the test fails in between.
#[cfg(unix)]
pub struct Locked(PathBuf);

#[cfg(unix)]
pub fn lock(dir: &Path) -> Locked {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    Locked(dir.to_path_buf())
}

#[cfg(unix)]
impl Drop for Locked {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

/// Where the answer says the first folder is on the sandbox.
pub fn pulled_to(answer: &Value) -> PathBuf {
    PathBuf::from(answer["pulled"]["folders"][0]["path"].as_str().unwrap())
}

pub fn read(at: PathBuf) -> String {
    std::fs::read_to_string(at).unwrap()
}

pub fn write(at: PathBuf, text: &str) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

/// Every file under `root` and what it holds, by its path from there.
pub fn tree(root: &Path) -> BTreeMap<String, String> {
    fn walk(dir: &Path, root: &Path, into: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let at = entry.unwrap().path();
            if at.is_dir() {
                walk(&at, root, into);
            } else {
                // By its parts: a backslash can be in a name where it doesn't separate.
                let parts = at.strip_prefix(root).unwrap().components();
                let parts: Vec<_> = parts.map(|c| c.as_os_str().to_string_lossy()).collect();
                into.insert(parts.join("/"), read(at));
            }
        }
    }
    let mut all = BTreeMap::new();
    walk(root, root, &mut all);
    all
}

pub fn out_of(answer: &Value) -> &str {
    answer["stdout"].as_str().unwrap()
}

/// Each of `lines` is in what the answer printed.
pub fn says(answer: &Value, lines: &[String]) {
    let out = out_of(answer);
    for line in lines {
        assert!(out.contains(line.as_str()), "{line:?} is not in:\n{out}");
    }
}

/// The heading over what a pull took that only this computer had.
pub fn only_here(host: &str) -> String {
    format!("Replaced or removed, with no record that {host} ever had this computer's copy:\n")
}
