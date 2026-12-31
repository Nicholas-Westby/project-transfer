//! The computers of a proof: real cores on this computer, each with a data
//! home and folders of its own, that pair and transfer as two computers
//! would.

use super::desk::Desk;
use crate::core_support::{ALL, batch, pairing_between, start, wait};
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, AppCore, TransferState, UiState};
use project_transfer::model::{CommandId, Direction, InstanceId, ProjectId};
use project_transfer::transfer::TransferRequest;
use std::collections::BTreeMap;
use tempfile::TempDir;

/// A computer without a window.
pub struct Other {
    pub core: AppCore,
    pub dir: TempDir,
}

impl Other {
    // A call of its own: the guard on a state would else be held for the
    // whole of a statement that gives the id to another call.
    pub fn id(&self) -> InstanceId {
        self.core.state().me.id
    }

    /// The same computer, with its window from now on.
    pub fn window(self) -> Desk {
        let mut desk = Desk::over(self.core, self.dir);
        desk.rest();
        desk
    }
}

/// A file in the folder of a computer, if it is there.
pub fn read(dir: &TempDir, rel: &str) -> Option<String> {
    std::fs::read_to_string(dir.path().join(rel)).ok()
}

/// Every file under `rel` of a computer, by its path in there, and what it
/// holds.
pub fn tree(dir: &TempDir, rel: &str) -> BTreeMap<String, String> {
    let root = dir.path().join(rel);
    let (mut files, mut folders) = (BTreeMap::new(), vec![root.clone()]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.strip_prefix(&root).unwrap().to_string_lossy();
            let text = std::fs::read(&path).unwrap();
            let text = String::from_utf8_lossy(&text).into_owned();
            files.insert(name.replace('\\', "/"), text);
        }
    }
    files
}

pub fn write(dir: &TempDir, rel: &str, text: &str) {
    let path = dir.path().join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A project in `src/<name>` of `dir`, holding `files`.
pub fn project(core: &AppCore, dir: &TempDir, name: &str, files: &[(&str, &str)]) -> ProjectId {
    batch::project(core, dir.path(), name, files)
}

/// Pushes or pulls all of `project`, as set-up for what a proof is about.
pub fn transfer(core: &AppCore, peer: InstanceId, project: ProjectId, direction: Direction) {
    assert!(may_transfer(core, peer, project, direction), "refused");
}

/// The same where the other computer may refuse it, as it then says.
pub fn may_transfer(
    core: &AppCore,
    peer: InstanceId,
    project: ProjectId,
    direction: Direction,
) -> bool {
    core.act(Action::Prepare(TransferRequest {
        peer,
        project,
        direction,
        send_everything: false,
        only_chosen: false,
    }));
    let failed = |s: &UiState| matches!(s.transfer, TransferState::Failed(_));
    wait(core, "the preview", |s| {
        failed(s) || matches!(s.transfer, TransferState::Ready(_))
    });
    if !failed(&core.state()) {
        core.act(Action::Execute);
        wait(core, "the transfer to end", |s| {
            failed(s) || matches!(s.transfer, TransferState::Finished(_))
        });
    }
    let went = !failed(&core.state());
    core.act(Action::DismissTransfer);
    core.settle();
    went
}

/// Waits until the two are paired and the first sees the other one online.
fn paired(a: &AppCore, b: &AppCore) {
    let [a_id, b_id] = [a, b].map(|c| c.state().me.id);
    wait(a, "the other computer to be online", |s| {
        s.peer(b_id)
            .is_some_and(|v| v.online && v.peer.granted == ALL)
    });
    wait(b, "this computer to be paired there", |s| {
        s.peer(a_id).is_some_and(|v| v.peer.granted == ALL)
    });
}

/// This computer and another one, paired as `pair` does it.
pub fn two() -> (Desk, Other) {
    let dirs = [(); 2].map(|_| TempDir::new().unwrap());
    let [a, b] = [&dirs[0], &dirs[1]].map(|d| start(d.path()));
    pair(a, b, dirs)
}

/// Pairs this computer, which gets the name Desk, with another one, Shed.
/// Each lets the other push and pull, and Shed is chosen here. Checks for
/// changes are off: they swap the plain buttons for cards of files.
pub fn pair(a: AppCore, b: AppCore, [here, there]: [TempDir; 2]) -> (Desk, Other) {
    for (core, name) in [(&a, "Desk"), (&b, "Shed")] {
        core.act(Action::Rename(name.into()));
        core.act(checks(false, 15));
        core.settle();
    }
    let (a, b) = pairing_between(a, b, ALL);
    b.act(Action::AnswerPair(Some(ALL)));
    a.act(Action::ConfirmPairCode(true));
    paired(&a, &b);
    a.act(Action::DismissPairing);
    b.act(Action::DismissPairPrompt);
    let mut desk = Desk::over(a, here);
    desk.rest();
    (
        desk,
        Other {
            core: b,
            dir: there,
        },
    )
}

/// Both of `two` with a project called Garden that holds `files`, in
/// `src/Garden` here and in `Dev/Garden` there. Its page shows.
pub fn both(files: &[(&str, &str)]) -> (Desk, Other, ProjectId) {
    let (mut desk, there) = two();
    let garden = desk.shared("Garden", files, &there);
    desk.show(garden);
    (desk, there, garden)
}

/// Whether projects of the group that shows are checked for changes.
pub fn checks(on: bool, every_min: u32) -> Action {
    Action::SetWatch {
        on,
        every_min,
        shown_group: true,
    }
}

/// A command that makes the folder `name` where it runs, in whatever shell.
pub fn makes(label: &str, name: &str) -> CommandText {
    CommandText::new(label, format!("mkdir {name}"))
}

/// What a proof has here before it begins.
impl Desk {
    pub fn project(&mut self, name: &str, files: &[(&str, &str)]) -> ProjectId {
        let id = project(&self.core, &self.dir, name, files);
        self.rest();
        id
    }

    /// A project that is on the other computer as well.
    pub fn shared(&mut self, name: &str, files: &[(&str, &str)], there: &Other) -> ProjectId {
        let id = self.project(name, files);
        transfer(&self.core, there.id(), id, Direction::Push);
        wait(&there.core, "the project there", |s| {
            s.project(id).is_some()
        });
        self.rest();
        id
    }

    pub fn command(&mut self, project: ProjectId, text: CommandText) -> CommandId {
        let label = text.label.clone();
        self.act(Action::AddCommand(project, text));
        let s = self.state();
        let all = &s.project(project).unwrap().commands;
        all.iter().find(|c| c.label == label).unwrap().id
    }

    /// Lets the other computer run `command`, as a tick in its sheet does.
    pub fn allow(&mut self, project: ProjectId, command: CommandId, there: &Other) {
        self.act(Action::AllowRemoteRuns(project, command, vec![there.id()]));
        let here = self.id();
        there.core.act(Action::SelectPeer(here));
        wait(&there.core, "the command there", |s| {
            let offered = s.remote_commands.get(&here);
            offered.is_some_and(|all| all.iter().any(|c| c.id == command))
        });
    }
}
