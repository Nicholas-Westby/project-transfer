//! What a transfer that finished did: how much it moved, how fast, what it
//! removed or left, and the files it could not write.

use super::theme::Palette;
use super::transfer_failed;
use super::widgets::{self, plural};
use crate::core::left_unticked;
use crate::model::Direction;
use crate::transfer::Summary;
use crate::units::{size, speed, took, written};
use egui::{RichText, Ui};
use std::time::Duration;

pub(super) fn finished(ui: &mut Ui, sum: &Summary, dir: Direction, peer: &str) {
    let pal = Palette::of(ui.ctx());
    super::side_marks::flow(ui, dir, peer);
    let went = written(sum.files, sum.folders);
    let verb = match dir {
        Direction::Push => format!("Pushed {went} to {peer}"),
        Direction::Pull => format!("Pulled {went} from {peer}"),
    };
    let elapsed = Duration::from_millis(sum.took_ms);
    ui.label(RichText::new(format!("{verb} in {}.", took(elapsed))).color(pal.ink));
    if sum.removed > 0 {
        widgets::muted(
            ui,
            format!(
                "Removed {} on {}.",
                plural(sum.removed, "file or folder", "files or folders"),
                match dir {
                    Direction::Push => peer,
                    Direction::Pull => widgets::this_computer(),
                }
            ),
        );
    }
    if let Some(left) = left_unticked(sum.unticked) {
        widgets::muted(ui, left);
    }
    if sum.files > 0 {
        let sent = match speed(sum.bytes, elapsed) {
            Some(rate) => format!("{} sent at {rate}.", size(sum.bytes)),
            None => format!("{} sent.", size(sum.bytes)),
        };
        widgets::small_muted(ui, sent);
    }
    for (head, failed) in transfer_failed::by_computer(&sum.failures, peer) {
        ui.add_space(8.0);
        ui.label(RichText::new(&head).color(pal.removed));
        super::scroll::text(
            ui,
            &head,
            head.trim_end_matches(':'),
            egui::ScrollArea::vertical().max_height(160.0),
            |ui| {
                for f in failed {
                    ui.label(widgets::mono(&f.rel).color(pal.ink));
                    widgets::small_muted(ui, &f.why);
                }
            },
        );
    }
}
