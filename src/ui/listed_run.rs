//! A transfer from the list on a project's page, once it was started: at
//! first only its card says that it runs, and where both computers changed
//! the file, the two copies show before anything is confirmed.

use super::App;
use crate::core::{Action, TransferState, UiState};
use crate::transfer::listed::Listed;
use crate::transfer::{Preview, TransferRequest};
use crate::viewer::{Copies, FileAsk};
use egui::Ui;

/// A file both computers changed, and the request that settles which copy
/// stays.
pub(super) type Compare = (TransferRequest, Listed);

impl App {
    /// Most of these are over before a sheet about them could be read, and
    /// the whole window would only flicker. So for its first half second
    /// the window goes on as it was.
    pub(super) fn start_quietly(&mut self, ui: &Ui, s: &mut UiState) {
        let under_way = matches!(
            s.transfer,
            TransferState::Preparing | TransferState::Running { .. }
        ) && s.by_program.is_none();
        self.follow_run(s);
        let left = self.view.cards.starting().filter(|_| under_way);
        self.view.cards.quiet = left.is_some();
        if let Some(left) = left {
            s.transfer = TransferState::Idle;
            ui.ctx().request_repaint_after(left);
        }
    }

    /// Tells the list on the page whether its user's own transfer is why the
    /// next check finds another one. A preview that was only looked at isn't,
    /// nor is what a program asked for.
    fn follow_run(&mut self, s: &UiState) {
        let asked = self.view.last_request.as_ref();
        let Some(asked) = asked.filter(|_| s.by_program.is_none()) else {
            return;
        };
        let (of, wrote) = match &s.transfer {
            TransferState::Ready(p) => (p.local_id(), false),
            TransferState::Failed(why) => (asked.project, why.writing),
            TransferState::Running { .. } | TransferState::Finished(_) => (asked.project, true),
            _ => return,
        };
        self.view.cards.wrote(of, wrote);
    }

    /// Opens both copies over the preview `p` that asks which one stays.
    pub(super) fn compare_first(&mut self, p: &Preview) {
        let Some((_, l)) = self.view.compare.take_if(|(r, _)| *r == p.request) else {
            return;
        };
        let mut folders = p.folders.iter().enumerate();
        let Some((i, f)) = folders.find(|(_, f)| f.folder == l.folder) else {
            return;
        };
        let change = f.plan.changes.iter().find(|c| c.rel() == l.rel);
        if let Some(copies) = change.and_then(|c| Copies::of(c, p.request.direction)) {
            self.act(Action::OpenFile(FileAsk::new(p, i, &l.rel, copies)));
        }
    }
}
