//! Proposed commands end to end: a program on the sandbox proposes them to
//! the host through the control API, and the host's user decides, as the
//! sheet lets them.
#![allow(dead_code)]

use crate::api_support::{Api, agent};
use crate::core_support::wait;
use project_transfer::core::{Action, AppCore};
use project_transfer::model::{CommandId, InstanceId, ProjectId};
use project_transfer::proposals::{Decide, Decision, Received, shown};
use serde_json::{Value, json};
use std::time::Duration;

pub fn propose(api: &Api, body: Value) -> (u16, Value) {
    api.post("/v1/proposals", body)
}

/// Proposes `body`, which the host takes in: the proposal's id.
pub fn proposed(api: &Api, body: Value) -> String {
    let (status, answer) = propose(api, body);
    assert_eq!(status, 202, "{answer}");
    answer["id"].as_str().unwrap().to_string()
}

/// One new command for `project`, named `name`, that prints `name`.
pub fn new_one(project: &str, name: &str) -> Value {
    json!({
        "project": project,
        "name": name,
        "command": format!("echo {}", name.to_lowercase().replace(' ', "-")),
        "reason": format!("So {name} can run there."),
    })
}

/// How proposal `id` stands, asked now.
pub fn asked(api: &Api, id: &str) -> Value {
    let (status, answer) = api.json(&format!("/v1/proposals/{id}"));
    assert_eq!(status, 200, "{answer}");
    answer
}

pub fn withdraw(api: &Api, id: &str) -> (u16, Value) {
    let mut answer = agent()
        .delete(format!("{}/v1/proposals/{id}", api.url))
        .header("Authorization", format!("Bearer {}", api.token))
        .call()
        .unwrap();
    let text = answer.body_mut().read_to_string().unwrap();
    let body = serde_json::from_str(&text).unwrap();
    (answer.status().as_u16(), body)
}

/// The proposal that waits on `core` first, once one does.
pub fn waiting(core: &AppCore) -> Received {
    wait(core, "a proposal to wait", |s| !s.proposals.is_empty());
    core.state().proposals[0].clone()
}

pub fn as_shown(state: &project_transfer::core::UiState, r: &Received, at: usize) -> Decision {
    let hash = if matches!(
        r.items[at].what,
        project_transfer::proposals::What::Groups(_)
    ) {
        project_transfer::proposals::groups::review(r, at, &state.projects, &state.me)
            .ok()
            .map(|v| v.hash)
    } else {
        shown(r, at, &state.projects, &state.me.input_types).map(|s| s.hash)
    };
    Decision::Accept {
        shown: hash.unwrap_or_default(),
    }
}

/// The user decides every item of `r` as the sheet would have it: accepts
/// those at `accept` as they show now, and rejects the rest.
pub fn decide(core: &AppCore, r: &Received, accept: &[usize], reply: &str) {
    let state = core.state();
    let items = (0..r.items.len())
        .map(|at| match accept.contains(&at) {
            true => (at, as_shown(&state, r, at)),
            false => (at, Decision::Reject(String::new())),
        })
        .collect();
    drop(state);
    send(core, r, items, reply);
}

/// The user accepts item `at` of `r` alone, as it shows now: the rest
/// still wait.
pub fn accept_only(core: &AppCore, r: &Received, at: usize) {
    let decision = as_shown(&core.state(), r, at);
    send(core, r, vec![(at, decision)], "");
}

/// The user's decisions on `r`, as the window sends them.
pub fn send(core: &AppCore, r: &Received, items: Vec<(usize, Decision)>, reply: &str) {
    core.act(Action::Proposal(Decide {
        from: r.from,
        id: r.id,
        items,
        reply: reply.into(),
    }));
    core.settle();
}

/// Who may run command `id` of `project` on `core`.
pub fn runs_for(core: &AppCore, project: ProjectId, id: CommandId) -> Vec<InstanceId> {
    let s = core.state();
    let p = s.project(project).unwrap();
    let c = p.commands.iter().find(|c| c.id == id).unwrap();
    c.remote
        .as_ref()
        .map(|r| r.computers.clone())
        .unwrap_or_default()
}

/// The command named `label` in `project` on `core`, if there is one.
pub fn named(core: &AppCore, project: ProjectId, label: &str) -> Option<CommandId> {
    let s = core.state();
    let p = s.project(project).unwrap();
    let found = p.commands.iter().find(|c| !c.deleted && c.label == label);
    found.map(|c| c.id)
}

/// Waits until nothing listens on `port` any more, as after its core
/// stopped.
pub fn freed(port: u16) {
    for _ in 0..2_400 {
        if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("port {port} stayed in use");
}
