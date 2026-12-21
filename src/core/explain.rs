use super::Core;
use crate::ignore_rules::{explain::Query, suggest};
use std::path::PathBuf;
use uuid::Uuid;

impl Core {
    pub(super) fn explain_path(&self, query: Query) {
        let ui = self.ui.clone();
        ui.lock().checking_path = Some(query.id);
        tokio::task::spawn_blocking(move || {
            let answer = query
                .rules
                .local(&query.path, query.root.as_deref())
                .map_err(|e| format!("{e:#}"));
            ui.update(|s| {
                if s.checking_path == Some(query.id) {
                    s.explanation = Some((query.id, answer));
                    s.checking_path = None;
                }
            });
        });
    }

    /// Each key in the field asks anew, so only the last one's answer is
    /// kept, and the reads for the others stop where they are. Until it
    /// comes the field narrows the answer it has.
    pub(super) fn suggest_paths(&self, id: Uuid, root: PathBuf, typed: String) {
        use std::sync::atomic::Ordering;
        let ui = self.ui.clone();
        let history = self.shared.store.recovery.clone();
        let latest = self.suggesting.clone();
        let mine = latest.fetch_add(1, Ordering::SeqCst) + 1;
        tokio::task::spawn_blocking(move || {
            if history.check_root(&root).is_err() {
                return;
            }
            let stale = || latest.load(Ordering::SeqCst) != mine;
            let paths = suggest::local(&root, &typed, &stale);
            if !stale() {
                ui.update(|s| s.suggestions = Some((id, paths.into())));
            }
        });
    }
}
