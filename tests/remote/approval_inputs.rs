//! What another computer supplies for a run that needs approval: whoever
//! decides is told each value and each file by its input, called as a run
//! sheet calls it.

use crate::chain_support::{chain, new_chain, step};
use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, AppCore, Approval, Given, Kept, RunStatus, UiState};
use project_transfer::input_types::{InputType, TypedInput};
use project_transfer::model::groups::Row;
use project_transfer::model::{CommandId, ProjectId};
use project_transfer::pictures::still::By;
use project_transfer::run_files::Look;
use std::path::{Path, PathBuf};

fn text(label: &str, inputs: &[(&str, &str)]) -> CommandText {
    let vars: Vec<String> = inputs.iter().map(|(v, _)| format!("\"${v}\"")).collect();
    let types = inputs.iter().map(|(var, id)| TypedInput {
        var: var.to_string(),
        kind: InputType::builtin(id),
    });
    CommandText::new(label, format!("echo {}", vars.join(" "))).typed(types.collect())
}

/// `text` on the host, each run of it for the sandbox to be approved.
fn gated(pair: &Pair, p: ProjectId, text: CommandText) -> CommandId {
    let id = pair.offered_with(p, text.clone());
    let who = vec![pair.sandbox_id];
    pair.host.act(Action::EditRemote(p, id, text, who, true));
    pair.host.settle();
    id
}

/// Files called that on the sandbox, of 3 bytes each.
fn files(ds: &Path, names: &[&str]) -> Vec<PathBuf> {
    let made = names.iter().map(|name| {
        let file = ds.join(name);
        std::fs::write(&file, "abc").unwrap();
        file
    });
    made.collect()
}

/// What the host's sheet has for each input, a file as "notes.md, 3". It
/// can read each, whose copy is here by then.
fn supplied(host: &AppCore) -> Vec<(String, Vec<String>)> {
    wait(host, "the request", |s| !s.approvals.is_empty());
    let ask = host.state().approvals[0].clone();
    for file in ask.files() {
        assert_eq!(std::fs::read(&file.path).unwrap(), b"abc", "{}", file.name);
    }
    let each = ask.supplied.iter().map(|one| {
        let given = match &one.given {
            Given::Value(value) => vec![value.clone()],
            Given::Files(all) => {
                let each = all.iter().map(|f| format!("{}, {}", f.name, f.size));
                each.collect()
            }
        };
        (one.name.clone(), given)
    });
    each.collect()
}

/// Allows `ask`, or turns it away, once its user looked at the first of its
/// files. All of them change after that.
fn answer(host: &AppCore, ask: &Approval, allow: bool) {
    let previews = host.state().previews.clone();
    // As the sheet does for a card in sight.
    let ctx = egui::Context::default();
    let first = &ask.files().next().unwrap().path;
    while previews.of(&ctx, first, By::Other).is_none() {
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    for file in ask.files() {
        std::fs::write(&file.path, "changed").unwrap();
    }
    host.act(Action::AnswerRun(ask.id, allow));
}

/// What the history shows of the files of the last run of `id`, all texts.
fn kept(host: &AppCore, p: ProjectId, id: CommandId) -> Vec<String> {
    let shown = |s: &UiState| -> Option<Vec<String>> {
        let past = s.history.recent(p, Row::Here(id)).next()?;
        let each = past.files.iter().map(|f| match f.kept() {
            Kept::Preview(shown) => match &shown.look {
                Look::Text(e) => Some(e.text.clone()),
                _ => None,
            },
            _ => None,
        });
        each.collect()
    };
    wait(host, "the previews", |s| shown(s).is_some());
    shown(&host.state()).unwrap()
}

fn told(each: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    let own = |all: &[&str]| all.iter().map(|t| t.to_string()).collect();
    each.iter()
        .map(|(n, all)| (n.to_string(), own(all)))
        .collect()
}

#[test]
fn a_command_tells_each_value_and_file_by_its_input() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let p = project(&pair.host, dh.path(), "garden");
    let inputs = [
        ("INPUT_HOST", "ip"),
        ("INPUT_REPORT", "file"),
        ("INPUT_SHOTS", "files"),
        ("INPUT_NOTES", "text"),
    ];
    let id = gated(&pair, p, text("Store", &inputs));
    let sent = vec![
        ("INPUT_REPORT".into(), files(ds.path(), &["pr.md"])),
        ("INPUT_SHOTS".into(), files(ds.path(), &["a.png", "b.png"])),
    ];
    let values = [
        ("INPUT_HOST", "10.0.0.7"),
        ("INPUT_REPORT", ""),
        ("INPUT_SHOTS", ""),
        ("INPUT_NOTES", ""),
    ];
    pair.run_with_files(p, id, &values, sent);
    let want = told(&[
        ("Host", &["10.0.0.7"]),
        ("Report", &["pr.md, 3"]),
        ("Shots", &["a.png, 3", "b.png, 3"]),
        ("Notes", &[""]),
    ]);
    assert_eq!(supplied(&pair.host), want);
}

/// Two steps can ask for the same input, so a chain says which step's. What
/// its user saw of a file is in the history of the chain and of the step.
#[test]
fn a_chain_tells_them_by_their_step_too() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let p = project(&pair.host, dh.path(), "garden");
    let check = command_with(&pair.host, p, text("Check", &[("INPUT_HOST", "ip")]));
    let store = [("INPUT_HOST", "ip"), ("INPUT_REPORT", "file")];
    let store = command_with(&pair.host, p, text("Store", &store));
    let steps = chain([step(check), step(store)]);
    let release = pair.offered_chain(p, "Release", steps.clone());
    let garden = pair.host.state().project(p).unwrap().clone();
    let mut edit = new_chain(&garden, "Release", steps, &[pair.sandbox_id]);
    (edit.id, edit.gated) = (Some(release), true);
    pair.host.act(Action::SaveChain(edit.into()));
    pair.host.settle();
    let values = [
        ("1.INPUT_HOST", "10.0.0.7"),
        ("2.INPUT_HOST", "10.0.0.8"),
        ("2.INPUT_REPORT", ""),
    ];
    let sent = vec![("2.INPUT_REPORT".into(), files(ds.path(), &["pr.md"]))];
    pair.run_with_files(p, release, &values, sent);
    let want = told(&[
        ("Host of step 1", &["10.0.0.7"]),
        ("Host of step 2", &["10.0.0.8"]),
        ("Report of step 2", &["pr.md, 3"]),
    ]);
    assert_eq!(supplied(&pair.host), want);
    let ask = pair.host.state().approvals[0].clone();
    answer(&pair.host, &ask, true);
    let run = pair.finished(release);
    assert!(matches!(run.status, RunStatus::Exited(Some(0))));
    for id in [release, store] {
        assert_eq!(kept(&pair.host, p, id), ["abc"]);
    }
}

/// Asked for by itself, in a chain that started without approval.
#[test]
fn a_step_tells_its_own_inputs_as_its_command_does() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let p = project(&pair.host, dh.path(), "garden");
    let store = [("INPUT_REPORT", "file"), ("INPUT_TAG", "line")];
    let store = gated(&pair, p, text("Store", &store));
    let release = pair.offered_chain(p, "Release", chain([step(store)]));
    let values = [("1.INPUT_REPORT", ""), ("1.INPUT_TAG", "v2")];
    let sent = vec![("1.INPUT_REPORT".into(), files(ds.path(), &["pr.md"]))];
    pair.run_with_files(p, release, &values, sent);
    let want = told(&[("Report", &["pr.md, 3"]), ("Tag", &["v2"])]);
    assert_eq!(supplied(&pair.host), want);
}

/// It is what they allowed, also where the file has changed since. Nothing
/// is kept of a run that they turned away.
#[test]
fn what_its_user_looked_at_before_they_allowed_a_run_is_in_its_history() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let p = project(&pair.host, dh.path(), "garden");
    let inputs = [("INPUT_REPORT", "file"), ("INPUT_SHOTS", "files")];
    let id = gated(&pair, p, text("Store", &inputs));
    let values = [("INPUT_REPORT", ""), ("INPUT_SHOTS", "")];
    for allow in [false, true] {
        let sent = vec![
            ("INPUT_REPORT".into(), files(ds.path(), &["pr.md"])),
            ("INPUT_SHOTS".into(), files(ds.path(), &["a.txt"])),
        ];
        pair.run_with_files(p, id, &values, sent);
        supplied(&pair.host);
        let ask = pair.host.state().approvals[0].clone();
        answer(&pair.host, &ask, allow);
        let run = pair.finished(id);
        assert_eq!(matches!(run.status, RunStatus::Exited(Some(0))), allow);
        if allow {
            assert_eq!(kept(&pair.host, p, id), ["abc", "changed"]);
        } else {
            let s = pair.host.state();
            assert!(s.history.recent(p, Row::Here(id)).next().is_none());
        }
    }
}
