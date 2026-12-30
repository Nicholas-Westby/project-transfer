//! Keep the result of pressing Run in sight as its first lines arrive.
//! The same command can show in both the project and the remote list.

use super::View;
use crate::core::{CommandRun, RunStatus};
use crate::model::{CommandId, InstanceId, ProjectId};
use egui::style::ScrollAnimation;
use egui::{Event, Rect, Ui};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(super) enum Panel {
    Here(CommandId),
    /// Of a project there, as one id can be in two of them. The last says
    /// whether the row is in the list of remote commands.
    There(InstanceId, ProjectId, CommandId, bool),
}

pub(super) struct Reveal {
    panel: Panel,
    asked: Instant,
    ready: bool,
    running: bool,
    height: f32,
}

impl View {
    /// Only Run in this window asks for a scroll. A peer can start a run
    /// of the very same command without moving the page.
    pub(super) fn show_output(&mut self, panel: Panel) {
        self.outputs.show(panel, true);
        self.reveal_output = Some(Reveal {
            panel,
            asked: Instant::now(),
            ready: false,
            running: false,
            height: 0.0,
        });
    }

    /// At the start of a frame, before any new run. Give way as soon as
    /// the user scrolls or goes on to something else.
    pub(super) fn follow_output(&mut self, ui: &Ui) {
        let Some(f) = &mut self.reveal_output else {
            return;
        };
        f.ready = true;
        let moved = ui.input(|i| {
            i.pointer.any_pressed()
                || i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::MouseWheel { .. }
                            | Event::Key { pressed: true, .. }
                            | Event::AccessKitActionRequest(_)
                    )
                })
        });
        // A failed request can leave the output of an earlier run in place.
        if moved || (!f.running && f.asked.elapsed() > Duration::from_secs(5)) {
            self.reveal_output = None;
        }
    }

    pub(super) fn reveal_panel(&mut self, ui: &Ui, panel: Panel, run: &CommandRun, rect: Rect) {
        let Some(f) = &mut self.reveal_output else {
            return;
        };
        if !f.ready || f.panel != panel || run.asked_by.is_some() || run.by_program {
            return;
        }
        // Ask only as the panel grows. Once the inner area scrolls, more
        // lines there don't move the page. A quick run may already be over.
        if rect.height() > f.height {
            ui.scroll_to_rect_animation(rect, None, ScrollAnimation::none());
        }
        f.height = rect.height();
        if run.status == RunStatus::Running {
            f.running = true;
        } else if f.running {
            self.reveal_output = None;
        }
    }
}
