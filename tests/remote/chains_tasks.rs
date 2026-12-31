//! Chains with steps that the app does itself, run for another computer: it
//! hears what they did by this computer's name, and nothing that names a
//! folder here. Also what such a step does where it needs a grant.

use crate::chain_support::{chain, step, untimed};
use crate::core_support::{ALL, wait};
use crate::remote_support::*;
use project_transfer::chain::{BuiltIn, Chain, Task, With};
use project_transfer::core::{Action, AppCore, FileGrant, RunStatus, TransferState};
use project_transfer::model::{CommandId, Direction, ProjectId};
use project_transfer::transfer::TransferRequest;
use std::path::PathBuf;
use tempfile::TempDir;

/// `garden`, the same on the host and the sandbox.
pub(crate) struct Two {
    pub(crate) pair: Pair,
    pub(crate) garden: ProjectId,
    /// Where the host has it, and the sandbox.
    pub(crate) here: PathBuf,
    pub(crate) there: PathBuf,
    dh: TempDir,
    _ds: TempDir,
}

pub(crate) fn two() -> Two {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let here = dh.path().join("src").join("garden");
    std::fs::write(here.join("one.txt"), "1").unwrap();
    let there = ds.path().join("Dev").join("garden");
    let two = Two {
        pair,
        garden,
        here,
        there,
        dh,
        _ds: ds,
    };
    two.allows(ALL);
    let host = &two.pair.host;
    host.act(Action::Prepare(TransferRequest {
        peer: two.pair.sandbox_id,
        project: garden,
        direction: Direction::Push,
        send_everything: false,
        only_chosen: false,
    }));
    wait(host, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    host.act(Action::Execute);
    wait(host, "the push to finish", |s| {
        matches!(s.transfer, TransferState::Finished(_))
    });
    host.act(Action::DismissTransfer);
    host.settle();
    assert!(two.there.join("one.txt").exists());
    two
}

impl Two {
    /// What the sandbox lets the host do.
    pub(crate) fn allows(&self, may: project_transfer::model::Permissions) {
        let host = self.pair.host_id;
        self.pair.sandbox.act(Action::SetAllows(host, may));
        self.pair.sandbox.settle();
    }

    /// `task` of the host, with the sandbox where it is with a computer.
    pub(crate) fn task(&self, task: Task) -> BuiltIn {
        let s = self.pair.host.state();
        let peer = &s.peer(self.pair.sandbox_id).unwrap().peer;
        let with = task.needs_computer().then(|| With::of(peer));
        let over = false;
        BuiltIn { task, with, over }
    }

    /// The sandbox lets the host pull and compare the project, and is asked
    /// each time.
    pub(crate) fn gated(&self) {
        let grant = FileGrant {
            computers: vec![self.pair.host_id],
            gated: true,
            ..Default::default()
        };
        let there = &self.pair.sandbox;
        there.act(Action::ConfigureFiles(self.garden, false, grant.clone()));
        there.act(Action::ConfigureCompare(self.garden, grant));
        there.settle();
    }

    pub(crate) fn offered(&self, steps: Chain) -> CommandId {
        self.pair.offered_chain(self.garden, "Release", steps)
    }

    /// How the sandbox's run of `chain` ended, and all it was told of it.
    pub(crate) fn asked(&self, chain: CommandId) -> (RunStatus, String) {
        self.pair.run(self.garden, chain, &[]);
        let run = self.pair.finished(chain);
        (run.status.clone(), text(&run))
    }

    fn names(&self) -> [String; 2] {
        let of = |core: &AppCore| core.state().me.name.clone();
        [of(&self.pair.host), of(&self.pair.sandbox)]
    }

    /// Nothing in `told` names a folder of the host's.
    fn keeps_folders(&self, told: &str) {
        let home = self.dh.path().file_name().unwrap().to_str().unwrap();
        assert!(!told.contains(home), "{told}");
        assert!(!told.contains("this computer"), "{told}");
    }
}

pub(crate) fn text(run: &project_transfer::core::CommandRun) -> String {
    let lines: Vec<_> = printed(run).iter().map(|(_, l)| untimed(l)).collect();
    lines.join("\n")
}

const OK: RunStatus = RunStatus::Exited(Some(0));

#[test]
fn a_chain_sends_its_files_to_the_computer_that_asked_for_it() {
    let two = two();
    let [host, sandbox] = two.names();
    std::fs::write(two.here.join("one.txt"), "1 more").unwrap();
    let release = two.offered(chain([
        step(two.task(Task::PushFiles)),
        step(two.task(Task::CompareProject)),
        step(two.task(Task::Backup)),
    ]));
    // What it may know before it runs it: a sentence for a version that
    // can't tell such a step, and no id of a computer.
    let known = two.pair.sandbox.state().remote_commands[&two.pair.host_id].clone();
    let outline = known[0].chain.as_ref().unwrap().chain.numbered();
    let push = &outline[0].1.command;
    assert_eq!(push.label, format!("Push files to {sandbox}"));
    let with = push.built_in.as_ref().unwrap().with.as_ref().unwrap();
    assert!(with.id.is_nil() && with.name == sandbox, "{with:?}");

    let (status, told) = two.asked(release);
    assert_eq!(status, OK, "{told}");
    two.keeps_folders(&told);
    assert!(
        told.contains(&format!("Pushed 1 file to {sandbox}")),
        "{told}"
    );
    let same = format!("`garden` on {host} matches the copy on {sandbox}.");
    assert!(told.contains(&same), "{told}");
    let day = "Saved the backup project-transfer-";
    assert!(
        told.contains(day) && told.contains(&format!(" on {host}.")),
        "{told}"
    );
    let there = std::fs::read_to_string(two.there.join("one.txt")).unwrap();
    assert_eq!(there, "1 more");
}

/// Why a step failed can name a folder of the computer that runs it, so
/// that shows only there.
#[test]
fn a_reason_that_names_a_folder_stays_on_the_computer_that_runs_the_chain() {
    let two = two();
    let [host, _] = two.names();
    // A file where the folder for backups would go.
    let backups = two.dh.path().join("home").join("backups");
    std::fs::write(&backups, "").unwrap();
    let release = two.offered(chain([step(two.task(Task::Backup))]));
    let (status, told) = two.asked(release);
    assert_ne!(status, OK, "{told}");
    two.keeps_folders(&told);
    let hidden =
        format!("`Backup` failed. Why shows only on {host}, as it can name folders there.");
    assert!(told.contains(&hidden), "{told}");
    let shown = text(&two.pair.host.state().command_runs[&release]);
    assert!(shown.contains(&backups.display().to_string()), "{shown}");
}

/// A folder that is missing here isn't emptied there: the rest goes, and
/// the output names it.
#[test]
fn a_push_leaves_a_missing_folder_out_and_says_so() {
    let two = two();
    let docs = two.dh.path().join("src").join("docs");
    std::fs::create_dir_all(&docs).unwrap();
    two.pair
        .host
        .act(Action::AddFolder(two.garden, docs.clone()));
    two.pair.host.settle();
    std::fs::write(two.here.join("one.txt"), "1 more").unwrap();
    let release = two.offered(chain([step(two.task(Task::PushFiles))]));
    std::fs::remove_dir(&docs).unwrap();
    let (status, told) = two.asked(release);
    assert_eq!(status, OK, "{told}");
    two.keeps_folders(&told);
    assert!(told.contains("Left out `docs`."), "{told}");
    assert!(told.contains("Pushed 1 file to "), "{told}");
}

/// What another computer allows is no secret, and the one that asked can
/// have it changed.
#[test]
fn a_step_that_is_not_allowed_says_so_to_whoever_asked() {
    let two = two();
    let [host, sandbox] = two.names();
    let push = two.offered(chain([step(two.task(Task::PushFiles))]));
    two.allows(crate::core_support::NONE);
    let (_, told) = two.asked(push);
    two.keeps_folders(&told);
    let why = format!("{sandbox} doesn't let {host} push to it.");
    assert!(told.contains(&why), "{told}");
}

/// What this computer has to work with tells nothing of whose it is.
#[test]
fn a_report_on_the_computer_goes_to_the_one_that_asked() {
    let two = two();
    let report = two.offered(chain([step(two.task(Task::Environment))]));
    let (status, told) = two.asked(report);
    assert_eq!(status, OK, "{told}");
    let version = format!("  Project Transfer: {}", env!("CARGO_PKG_VERSION"));
    for line in ["System", &version, "Volumes", "Tools"] {
        assert!(told.lines().any(|l| l == line), "{line:?} in\n{told}");
    }
    two.keeps_folders(&told);
}

/// Whoever is asked has nothing left to answer, and no file comes.
#[test]
fn stop_ends_a_step_that_waits_for_an_approval() {
    let two = two();
    let [_, sandbox] = two.names();
    two.allows(crate::core_support::NONE);
    two.gated();
    std::fs::write(two.there.join("two.txt"), "2").unwrap();
    let pull = two.offered(chain([
        step(two.task(Task::PullFiles)),
        step(two.task(Task::Backup)),
    ]));
    two.pair.run(two.garden, pull, &[]);
    let (host, there) = (&two.pair.host, &two.pair.sandbox);
    wait(host, "the step to say what it waits for", |s| {
        let at = s.command_runs.get(&pull).and_then(|r| r.at.as_deref());
        at == Some(&format!("Waiting for approval on {sandbox}"))
    });
    wait(there, "the request", |s| !s.approvals.is_empty());
    host.act(Action::StopCommand(pull));
    let run = two.pair.finished(pull);
    assert_eq!(run.status, RunStatus::Exited(None), "{}", text(&run));
    wait(there, "the request to go", |s| s.approvals.is_empty());
    assert!(!two.here.join("two.txt").exists());
    assert!(!two.dh.path().join("home").join("backups").exists());
}

/// Files that one Pull files or Push files grant is for go by that grant,
/// with the approval it asks for, and a look by the one for a look.
#[test]
fn a_step_goes_by_the_grant_there_is_for_it() {
    let two = two();
    let [_, sandbox] = two.names();
    two.allows(crate::core_support::NONE);
    let there = &two.pair.sandbox;
    two.gated();
    std::fs::write(two.there.join("two.txt"), "2").unwrap();
    let release = two.offered(chain([
        step(two.task(Task::PullFiles)),
        step(two.task(Task::CompareProject)),
    ]));
    two.pair.run(two.garden, release, &[]);
    for _ in 0..2 {
        wait(&two.pair.host, "the step to say what it waits for", |s| {
            let at = s.command_runs.get(&release).and_then(|r| r.at.as_deref());
            at == Some(&format!("Waiting for approval on {sandbox}"))
        });
        wait(there, "the request", |s| !s.approvals.is_empty());
        let asked = there.state().approvals[0].id;
        there.act(Action::AnswerRun(asked, true));
        wait(there, "the answer to be taken", |s| {
            s.approvals.iter().all(|a| a.id != asked)
        });
    }
    let run = two.pair.finished(release);
    let told = text(&run);
    assert_eq!(run.status, OK, "{told}");
    two.keeps_folders(&told);
    assert!(
        told.contains(&format!("Pulled 1 file from {sandbox}")),
        "{told}"
    );
    assert!(told.contains("`garden` on "), "{told}");
    assert_eq!(
        std::fs::read_to_string(two.here.join("two.txt")).unwrap(),
        "2"
    );
}
