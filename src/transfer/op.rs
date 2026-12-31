//! The small changes besides file content, applied the same way by the
//! computer that pulls and by the one that receives a push.

use super::Applier;
use super::part_gone::part_gone;
use crate::recovery::Stamp;

#[derive(Clone, Copy)]
pub enum Op<'a> {
    MakeDir,
    Symlink(&'a str),
    SetMtime(i64),
    Remove(bool),
}

/// Why a change could not be made.
pub struct NotMade {
    pub why: String,
    /// Whether a folder was going when it failed (`part_gone`).
    pub part_gone: bool,
}

impl Op<'_> {
    /// Applies it under `a`. A failure says which step failed, since the
    /// same disk error means different things for each. Returns what
    /// `Applier::set_mtime` does.
    pub fn apply(self, a: &Applier, rel: &str) -> Result<Option<Stamp>, NotMade> {
        let none = |()| None;
        let (step, done) = match self {
            Op::MakeDir => ("create the folder", a.make_dir(rel).map(none)),
            Op::Symlink(target) => ("create the link", a.make_symlink(rel, target).map(none)),
            Op::SetMtime(ms) => ("set its modified time", a.set_mtime(rel, ms)),
            Op::Remove(is_dir) => ("remove it", a.remove(rel, is_dir).map(none)),
        };
        done.map_err(|e| NotMade {
            why: format!("Could not {step}: {e}"),
            part_gone: part_gone(&e),
        })
    }
}
