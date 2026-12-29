//! What a preview says besides what goes: that nothing does, which names it
//! skips, and what is newer on the receiving computer, which it unticked
//! itself or which would still lose work.

use super::preview_line::path_line;
use super::preview_view::{Lists, list};
use super::theme::Palette;
use super::widgets::plural;
use super::{preview, said};
use crate::manifest::Change;
use crate::model::{Direction, TransferKind};
use crate::transfer::{Apart, FolderPreview, Preview};
use egui::Ui;

/// What previews in which nothing goes say of the two computers.
pub(super) fn nothing<'a>(
    kind: TransferKind,
    all: impl IntoIterator<Item = &'a Preview>,
    peer: &str,
) -> String {
    let but = but_skipped(all);
    match kind {
        TransferKind::Push => {
            format!("Nothing to push. {peer} already matches this computer{but}.")
        }
        TransferKind::Pull => {
            format!("Nothing to pull. This computer already matches {peer}{but}.")
        }
        TransferKind::Sync => format!("Nothing to sync. Both computers already match{but}."),
    }
}

/// Ends the words that the two copies match, as what is skipped still
/// differs. The list of it says why.
pub(super) fn but_skipped<'a>(all: impl IntoIterator<Item = &'a Preview>) -> &'static str {
    let skips = |f: &FolderPreview| !f.skipped.is_empty() || !f.left_in_place.is_empty();
    match all.into_iter().any(|p| p.folders.iter().any(skips)) {
        true => ", apart from what is skipped",
        false => "",
    }
}

/// The names that `p` skips, each with why, if there are any.
pub(super) fn skipped(ui: &mut Ui, p: &Preview, what: Lists<'_>) {
    let pal = Palette::of(ui.ctx());
    let skipped = preview::skipped(p);
    if skipped.is_empty() {
        return;
    }
    let files = plural(skipped.len() as u64, "file", "files");
    let header = format!("Skipped ({files})");
    let called = what.called(&header);
    let r = list(ui, "Skipped", header, true, |ui| {
        for s in &skipped {
            let r = ui.label(path_line(s, pal.changed, pal.ink));
            said::label(&r, s);
        }
    });
    ui.ctx()
        .accesskit_node_builder(r.header_response.id, |n| n.set_label(called));
}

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

/// What added files take the place of, where nothing shows that the sending
/// computer had it: a file under a new name looks as if it cost nothing.
/// What is newer there, `newer` tells.
pub(super) fn written_over(p: &Preview, peer: &str) -> Option<String> {
    let place = match p.request.direction {
        Direction::Push => format!("on {peer}"),
        Direction::Pull => "on this computer".to_string(),
    };
    let lost = |f: &FolderPreview, rel: &str| {
        let known = f.newer.contains(rel) || !f.unproven.contains(rel);
        !known && !f.is_unticked(rel)
    };
    let all = p.folders.iter();
    let all = all.flat_map(|f| f.over.iter().filter(move |(rel, _)| lost(f, rel)));
    let (mut files, mut by_case) = (0, true);
    for (rel, old) in all {
        files += 1;
        by_case &= Apart::of(rel, old) == Apart::Case;
    }
    let (replace, whose) = match (files, by_case) {
        (0, _) => return None,
        (1, true) => ("file replaces one", "name differs only by case"),
        (1, false) => ("file replaces one", "name is spelled another way"),
        (_, true) => ("files replace ones", "names differ only by case"),
        (_, false) => ("files replace ones", "names are spelled another way"),
    };
    Some(format!(
        "{files} added {replace} {place} whose {whose}. Check before you continue."
    ))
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
