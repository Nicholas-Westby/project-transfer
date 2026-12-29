//! The notes at the top of a preview about what is newer on the receiving
//! computer: what the preview unticked itself, and what still loses work.

use super::widgets::plural;
use crate::manifest::Change;
use crate::model::Direction;
use crate::transfer::Preview;

/// What happens to the changes that would overwrite or remove something
/// newer on the receiving computer: those still ticked first, as they
/// lose work, then those left unticked, which the preview unticked itself,
/// and what else it unticked as that computer changed it too.
pub(super) fn newer(p: &Preview, peer: &str) -> Vec<String> {
    let (place, whose) = match p.request.direction {
        Direction::Push => (format!("on {peer}"), peer),
        Direction::Pull => ("on this computer".to_string(), "this computer"),
    };
    // Files and folders: unticked, then replaced, then removed, then those
    // unticked that aren't newer.
    let mut n = [[0u64; 2]; 4];
    for f in &p.folders {
        // Where nothing is ticked at first, one more line that isn't says
        // nothing, unless its user had asked for it.
        let told = |rel: &str| !p.request.only_chosen || f.held.contains(rel);
        for c in &f.plan.changes {
            let rel = c.rel();
            let fate = match (f.newer.contains(rel), f.is_unticked(rel)) {
                (true, true) if told(rel) => 0,
                (false, true) if f.held.contains(rel) => 3,
                (_, true) | (false, _) => continue,
                _ if matches!(c, Change::RemoveFile(_) | Change::RemoveDir { .. }) => 2,
                _ => 1,
            };
            n[fate][usize::from(c.is_dir())] += 1;
        }
    }
    let [left, replaced, removed, changed] = n;
    let mut notes = Vec::new();
    let lost = [replaced[0] + removed[0], replaced[1] + removed[1]];
    if lost != [0, 0] {
        let how = match (replaced != [0, 0], removed != [0, 0]) {
            (true, false) => "replaced",
            (false, true) => "removed",
            _ => "replaced or removed",
        };
        notes.push(format!(
            "{} newer {place} will be {how}. Check before you continue.",
            files_and_folders(lost)
        ));
    }
    for (left, which) in [
        (left, format!("newer {place}")),
        (
            changed,
            format!("that {whose} may have changed or removed since"),
        ),
    ] {
        let (is, it, stays) = match left {
            [0, 0] => continue,
            [0, 1] | [1, 0] => ("is", "it", "it stays as it is"),
            _ => ("are", "them", "they stay as they are"),
        };
        notes.push(format!(
            "{} {which} {is} unticked, so {stays}. Tick {it} to include {it} anyway.",
            files_and_folders(left)
        ));
    }
    notes
}

/// "2 files", "1 folder", "2 files and 1 folder".
fn files_and_folders([files, folders]: [u64; 2]) -> String {
    match (files, folders) {
        (f, 0) => plural(f, "file", "files"),
        (0, d) => plural(d, "folder", "folders"),
        (f, d) => format!(
            "{} and {}",
            plural(f, "file", "files"),
            plural(d, "folder", "folders")
        ),
    }
}
