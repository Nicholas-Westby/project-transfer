//! The highlights are a film of sample projects. Each scene has one of the
//! tours' checked recordings, caption and timing. Its drawing is a function
//! of the playhead alone, so pausing or seeking needs no stored frames.
mod art;

use super::{
    Target,
    controls::{self, Action},
    options::Options,
    session::Session,
    stage,
};
use crate::ui::{dialogs, sheet_room, widgets};
use egui::{Id, Ui};

pub(super) const SCENES: &[Target] = &[
    Target::Nearby,
    Target::FolderTable,
    Target::Push,
    Target::Lines,
    Target::Kinds,
    Target::Remote,
    Target::NoteSend,
];

pub(super) fn show(ui: &Ui, _id: Id, s: &mut Session, opts: &mut Options, failed: bool) -> Action {
    let r = dialogs::sheet(ui, "highlights", 740., true, |ui| {
        let small = stage::small(ui.ctx().content_rect());
        if !s.started {
            dialogs::sheet_title_unasked(ui, "Welcome to Project Transfer");
            let seconds: f32 = s.steps.iter().map(|(_, take)| take.clip.duration()).sum();
            // The words first: a low window has no room for all of it.
            let words = |ui: &mut Ui| {
                ui.label(format!(
                    "See two computers work together in {:.0} seconds. Watch with narration or \
                     read along. You can play this again in Help under Tours.",
                    seconds / opts.speed()
                ));
                ui.add_space(10.);
            };
            let still = |ui: &mut Ui, tall| art::frame(ui, tall, Target::Push, 0.46);
            sheet_room::whole(ui, (72., 0.), words, still);
            ui.add_space(10.);
            return controls::controls(ui, opts, |ui, _| {
                if widgets::primary(ui, "Watch highlights").clicked() {
                    s.started = true;
                    s.focus_pause = true;
                    s.paused = false;
                }
                if ui.button("Skip").clicked() {
                    return Action::Close;
                }
                Action::None
            });
        }
        let fraction = if opts.quiet {
            0.62
        } else {
            s.seconds / s.current().clip.duration()
        };
        // Keep the controls and captions in reach even in a zoomed window.
        let foot = if small { 108. } else { 88. };
        let scene = |ui: &mut Ui, tall| art::frame(ui, tall, s.target(), fraction);
        sheet_room::whole(ui, (32., foot), |_| {}, scene);
        ui.add_space(8.);
        controls::playback(ui, s, opts, false, failed && !opts.muted)
    });
    // As in a tour: once it plays only End video and Escape end it, as a
    // click beside it may have been meant for one of its buttons.
    match r.dismissed && !(s.started && r.beside) {
        true => Action::Close,
        false => r.inner,
    }
}
