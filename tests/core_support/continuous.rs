//! A continuous push or pull between the two cores: `garden` on both, alike
//! since one transfer, and a way between them that a test can close.

use super::batch::project;
use super::door::Door;
use super::{ALL, start_paced, wait, wait_within};
use project_transfer::core::{
    Action, AppCore, ContinuousPace, OnNow, Ongoing, RunStatus, TransferState,
};
use project_transfer::model::{CommandId, Direction, InstanceId, Permissions, ProjectId};
use project_transfer::remote_commands::{Continuous, Stops};
use project_transfer::transfer::TransferRequest;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Quick enough for a test, and an hour is as long as its hangs may take.
pub fn quick() -> ContinuousPace {
    ContinuousPace {
        quiet: Duration::from_millis(30),
        most: Duration::from_millis(300),
        look: Duration::from_secs(2),
        often: Duration::from_millis(200),
        lost: Duration::from_secs(4),
        again: Duration::from_millis(50),
        minute: Duration::from_secs(60),
        goodbye: Duration::from_secs(60),
    }
}

/// A and B, where A starts everything.
pub struct Two {
    pub a: AppCore,
    pub b: AppCore,
    pub a_id: InstanceId,
    pub b_id: InstanceId,
    pub web: ProjectId,
    /// Its folder on each.
    pub here: PathBuf,
    pub there: PathBuf,
    pub door: Door,
}

/// Paired, with nothing in common yet. `files` are A's. B has no way to A
/// other than the door, or closing that would close none.
pub fn paired_with(da: &Path, db: &Path, files: &[(&str, &str)], pace: ContinuousPace) -> Two {
    paired(da, db, files, (pace, true))
}

fn paired(da: &Path, db: &Path, files: &[(&str, &str)], how: (ContinuousPace, bool)) -> Two {
    let (pace, behind) = how;
    let (a, b) = (start_paced(da, pace, behind), start_paced(db, pace, false));
    let door = Door::to(&b);
    let (a_id, b_id) = (a.state().me.id, b.state().me.id);
    a.act(Action::AddByAddress(door.at.to_string()));
    wait(&a, "B to be found", |s| !s.discovered.is_empty());
    let target = a.state().discovered[0].clone();
    a.act(Action::Pair {
        target,
        requested: ALL,
        offered: ALL,
    });
    wait(&b, "the pairing prompt", |s| s.pair_prompt.is_some());
    b.act(Action::AnswerPair(Some(ALL)));
    a.act(Action::ConfirmPairCode(true));
    wait(&a, "B to be online with its grants", |s| {
        s.peer(b_id)
            .is_some_and(|v| v.online && v.peer.granted == ALL)
    });
    wait(&b, "B to list A", |s| s.peer(a_id).is_some());
    let web = project(&a, da, "garden", files);
    Two {
        a,
        b,
        a_id,
        b_id,
        web,
        here: da.join("src/garden"),
        there: db.join("Dev/garden"),
        door,
    }
}

/// The same, with the project pushed once.
pub fn two(da: &Path, db: &Path, files: &[(&str, &str)]) -> Two {
    two_with(da, db, files, quick())
}

/// The same, where B looks at A's copy too.
pub fn two_open(da: &Path, db: &Path, files: &[(&str, &str)]) -> Two {
    let t = paired(da, db, files, (quick(), false));
    t.transfer(Direction::Push);
    t
}

pub fn two_with(da: &Path, db: &Path, files: &[(&str, &str)], pace: ContinuousPace) -> Two {
    let t = paired_with(da, db, files, pace);
    t.transfer(Direction::Push);
    t
}

impl Two {
    pub fn ask(&self, direction: Direction) -> TransferRequest {
        TransferRequest {
            peer: self.b_id,
            project: self.web,
            direction,
            send_everything: false,
            only_chosen: false,
        }
    }

    /// An ordinary transfer, through its preview.
    pub fn transfer(&self, direction: Direction) {
        self.a.act(Action::Prepare(self.ask(direction)));
        wait(&self.a, "the preview", |s| {
            matches!(s.transfer, TransferState::Ready(_))
        });
        self.a.act(Action::Execute);
        wait_within(&self.a, LONG, "the transfer to finish", |s| {
            matches!(s.transfer, TransferState::Finished(_))
        });
        self.a.act(Action::DismissTransfer);
        self.a.settle();
        wait(&self.b, "B to hear of it", |s| {
            s.project(self.web).is_some()
        });
    }

    /// The command, added on A.
    pub fn command(&self, direction: Direction, stops: Stops) -> CommandId {
        let set = Continuous {
            direction,
            with: Some(self.b_id),
            stops,
        };
        let add = Action::ContinuousCommand(self.web, None, set, String::new());
        self.a.act(add);
        self.a.settle();
        let s = self.a.state();
        let mut all = s.project(self.web).unwrap().commands.iter();
        let ours = all.find(|c| Continuous::of(c) == Some(set));
        ours.unwrap_or_else(|| panic!("not added: {:#?}", s.activity))
            .id
    }

    pub fn run(&self, id: CommandId) {
        self.a.act(Action::RunContinuous(self.web, id));
        self.a.settle();
    }

    /// Adds it, runs it and waits until its first pass is through.
    pub fn on(&self, direction: Direction) -> CommandId {
        let id = self.command(direction, Stops::IdleHour);
        self.run(id);
        self.waits(id);
        // The other computer hears of it as it goes on.
        wait(&self.b, "B to show it", |s| {
            s.continuous.iter().any(|o| o.direction == direction)
        });
        id
    }

    /// Waits until it is on with nothing left to do.
    pub fn waits(&self, id: CommandId) {
        wait(&self.a, "it to wait for a change", |s| {
            s.ongoing(id).is_some_and(|o| o.now == OnNow::Waiting)
        });
    }

    /// The same once a save has arrived, before a Stop: the system can tell
    /// of one save twice, and until it has taken another look it says that
    /// something may not have gone.
    pub fn settles(&self, id: CommandId) {
        std::thread::sleep(Duration::from_millis(400));
        self.waits(id);
    }

    pub fn ongoing(&self, id: CommandId) -> Ongoing {
        let s = self.a.state();
        let on = s.ongoing(id).cloned();
        on.unwrap_or_else(|| panic!("it isn't on: {:#?}", s.command_runs.get(&id)))
    }

    /// Waits until so many files are counted, which each has a line by then.
    /// A pass that is through in a moment shows as nothing else, so that one
    /// `waits` for a change all the while.
    pub fn counts(&self, id: CommandId, files: u64) {
        wait(&self.a, "the files to be counted", |s| {
            s.ongoing(id).is_some_and(|o| o.files == files)
        });
    }

    /// What it printed, without the times.
    pub fn printed(&self, id: CommandId) -> Vec<String> {
        printed(&self.a, id)
    }

    /// The first line of a push that found nothing to do as it began.
    pub fn nothing_yet(&self) -> String {
        let name = self.b_name();
        format!("Nothing to push yet. What changes here goes to {name} from now on.")
    }

    /// Waits until its output has a line that holds `text`.
    pub fn says(&self, id: CommandId, text: &str) {
        wait(&self.a, &format!("it to say {text:?}"), |s| {
            let run = s.command_runs.get(&id);
            run.is_some_and(|r| r.lines.iter().any(|l| l.text.contains(text)))
        });
    }

    /// Waits until it is over, and gives how its row stands then.
    pub fn over(&self, id: CommandId) -> (RunStatus, Option<String>) {
        wait(&self.a, "it to end", |s| {
            s.ongoing(id).is_none()
                && s.command_runs
                    .get(&id)
                    .is_some_and(|r| r.status != RunStatus::Running)
        });
        let s = self.a.state();
        let run = &s.command_runs[&id];
        (
            run.status.clone(),
            run.state.as_ref().map(|s| s.words.clone()),
        )
    }

    pub fn b_allows(&self, allows: Permissions) {
        self.b.act(Action::SetAllows(self.a_id, allows));
        self.b.settle();
    }

    pub fn b_name(&self) -> String {
        self.b.state().me.name.clone()
    }

    pub fn a_name(&self) -> String {
        self.a.state().me.name.clone()
    }
}

pub fn printed(core: &AppCore, id: CommandId) -> Vec<String> {
    let s = core.state();
    let Some(run) = s.command_runs.get(&id) else {
        return Vec::new();
    };
    let lines = run.lines.iter().map(|l| match l.text.split_once("  ") {
        Some((_, text)) => text.to_owned(),
        None => panic!("a line without a time: {}", l.text),
    });
    lines.collect()
}

/// Every line of Activity.
pub fn activity(core: &AppCore) -> Vec<String> {
    core.state()
        .activity
        .iter()
        .map(|l| l.text.clone())
        .collect()
}

/// A line that says how one ended, without what it adds where it isn't sure
/// that all went: the system can tell of a save once more, and on a busy
/// computer so late that a Stop comes before the next look.
pub fn without_doubt(line: &str) -> &str {
    let doubt = line.find(" What changed here in the last ");
    &line[..doubt.unwrap_or(line.len())]
}

/// Waits until `path` holds `text`, whoever writes it.
pub fn arrives(path: &Path, text: &str) {
    until(&format!("{} to hold {text:?}", path.display()), || {
        std::fs::read_to_string(path).is_ok_and(|t| t == text)
    });
}

/// What a test may wait for files at the most, which only ends one that
/// hangs: each that goes or comes is written out to the disk, and a disk that
/// has more to do takes minutes over many of them.
const LONG: Duration = Duration::from_secs(300);

pub fn until(what: &str, f: impl Fn() -> bool) {
    let end = std::time::Instant::now() + LONG;
    while !f() {
        assert!(
            std::time::Instant::now() < end,
            "timed out waiting for {what}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Writes a file, and the folders it is in.
pub fn save(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}
