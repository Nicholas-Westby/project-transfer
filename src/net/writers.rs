//! At most one transfer writes into a project's folders on this computer
//! at a time: a push another computer sends here, or a pull this computer
//! runs. Two at once would each write over what the other just put there,
//! and the record of the last transfer would hold whichever ended last.

use crate::model::{InstanceId, ProjectId};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// Which transfer writes into which project here just now.
#[derive(Clone, Default)]
pub struct Writers(Arc<Mutex<Held>>);

#[derive(Default)]
struct Held {
    /// Each project's writer, and the number its claim was given.
    by: HashMap<ProjectId, (Writer, u64)>,
    last: u64,
    paths: HashMap<PathBuf, (ProjectId, u64)>,
}

/// A transfer that writes into a project here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Writer {
    pub way: Way,
    /// The other computer.
    pub peer: InstanceId,
    /// Its name.
    pub computer: String,
    /// The project's name, as that transfer has it.
    pub project: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// The other computer pushes the project here.
    PushedHere,
    /// This computer pulls the project from the other one.
    PulledHere,
}

/// Why this computer's pull didn't start: another transfer writes into the
/// project here. Nothing was written, and asking again later helps.
#[derive(Debug)]
pub struct Busy(pub String);

impl std::fmt::Display for Busy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Busy {}

/// Held while a transfer writes; dropping it lets the next one in.
#[must_use = "the project is free again as soon as this is dropped"]
pub struct Writing {
    writers: Writers,
    project: ProjectId,
    number: u64,
}

impl Writers {
    pub(crate) fn busy(&self) -> bool {
        !self.lock().by.is_empty()
    }

    /// Lets `who` write into `project`, or says which transfer already does.
    pub fn claim(&self, project: ProjectId, who: Writer) -> Result<Writing, Writer> {
        let mut held = self.lock();
        if let Some((other, _)) = held.by.get(&project) {
            // A computer pushes one project at a time, so its push still
            // held here is over: stopped, its connection not yet seen to
            // close, or cut off when that computer restarted.
            let again = |w: &Writer| w.way == Way::PushedHere && w.peer == who.peer;
            if !(again(other) && again(&who)) {
                return Err(other.clone());
            }
        }
        held.last += 1;
        let number = held.last;
        held.by.insert(project, (who, number));
        Ok(Writing {
            writers: self.clone(),
            project,
            number,
        })
    }

    /// Holds `project` for a push from `computer`, which calls it `name`,
    /// or says to that computer why `me` turns the push away.
    pub fn claim_push(
        &self,
        project: ProjectId,
        peer: InstanceId,
        computer: &str,
        name: &str,
        me: &str,
    ) -> Result<Writing, String> {
        let who = Writer {
            way: Way::PushedHere,
            peer,
            computer: computer.into(),
            project: name.into(),
        };
        self.claim(project, who)
            .map_err(|other| other.to_pusher(me, name))
    }

    /// Holds `project` for this computer's pull of it from `computer`, or
    /// says why the pull doesn't start. `name` is this computer's name for
    /// the project, which one new here has none of yet: a push into it that
    /// the pull meets is told by the name it pushes.
    pub fn claim_pull(
        &self,
        project: ProjectId,
        peer: InstanceId,
        computer: &str,
        name: Option<&str>,
    ) -> Result<Writing, Busy> {
        let who = Writer {
            way: Way::PulledHere,
            peer,
            computer: computer.into(),
            project: name.unwrap_or_default().into(),
        };
        self.claim(project, who).map_err(|other| {
            let name = name.unwrap_or(&other.project);
            Busy(other.to_puller(name))
        })
    }

    /// The transfer that writes into `project` here just now, if any does.
    pub fn of(&self, project: ProjectId) -> Option<Writer> {
        self.lock().by.get(&project).map(|(w, _)| w.clone())
    }

    fn lock(&self) -> MutexGuard<'_, Held> {
        // A panic while the map was held left it whole: each change is one
        // insert or one remove.
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Writing {
    /// Distinct projects can intentionally share a destination. Keep the
    /// claim until the whole transfer ends, including between folders.
    pub fn reserve(&self, path: &Path) -> Result<(), Busy> {
        let path = path.canonicalize().unwrap_or_else(|_| path.to_owned());
        let mut held = self.writers.lock();
        if held
            .by
            .get(&self.project)
            .is_none_or(|(_, n)| *n != self.number)
        {
            return Err(Busy("A newer transfer took this one's place.".into()));
        }
        if held
            .paths
            .get(&path)
            .is_some_and(|(p, _)| *p != self.project)
        {
            return Err(Busy(format!(
                "Another project is writing to {}. Try again once that transfer ends.",
                path.display()
            )));
        }
        held.paths.insert(path, (self.project, self.number));
        Ok(())
    }

    /// Whether this transfer still holds its project, which a newer push
    /// from the same computer takes over.
    pub fn held(&self) -> bool {
        let held = self.writers.lock();
        held.by
            .get(&self.project)
            .is_some_and(|(_, n)| *n == self.number)
    }
}

impl Drop for Writing {
    fn drop(&mut self) {
        let mut held = self.writers.lock();
        held.paths.retain(|_, (_, n)| *n != self.number);
        if held
            .by
            .get(&self.project)
            .is_some_and(|(_, n)| *n == self.number)
        {
            held.by.remove(&self.project);
        }
    }
}

impl Writer {
    /// Why `me` turns away a push of `project` while this transfer writes
    /// into it, said to the computer that pushes.
    pub fn to_pusher(&self, me: &str, project: &str) -> String {
        let other = &self.computer;
        let doing = match self.way {
            Way::PushedHere => format!("{other} is pushing `{project}` to {me}"),
            Way::PulledHere => format!("{me} is pulling `{project}` from {other}"),
        };
        format!("{doing} right now, so nothing was pushed. Push again once that is done.")
    }

    /// Why this computer's pull of `project` doesn't start while this
    /// transfer writes into it.
    pub fn to_puller(&self, project: &str) -> String {
        let other = &self.computer;
        let doing = match self.way {
            Way::PushedHere => format!("{other} is pushing `{project}` to this computer"),
            Way::PulledHere => format!("This computer is already pulling `{project}` from {other}"),
        };
        format!("{doing} right now, so nothing was pulled. Pull again once that is done.")
    }
}

#[cfg(test)]
#[path = "writers_tests.rs"]
mod tests;
