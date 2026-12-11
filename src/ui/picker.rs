//! Native folder and file pickers, behind a trait so tests never open a
//! window.

use std::path::PathBuf;

pub trait FolderPicker {
    /// Blocks until a folder is chosen or the picker is cancelled.
    fn pick_folder(&self, title: &str) -> Option<PathBuf>;

    /// Blocks until files are chosen, one or `many`, or the picker is
    /// cancelled, which chooses none.
    fn pick_files(&self, title: &str, many: bool) -> Vec<PathBuf>;
}

/// The platform's own folder picker. It is modal, so blocking the UI thread
/// while it is open is what the person expects. On Linux it is the one the
/// desktop's portal shows or, where no portal shows one, GTK's.
#[derive(Default)]
pub struct NativePicker;

impl FolderPicker for NativePicker {
    fn pick_folder(&self, title: &str) -> Option<PathBuf> {
        #[cfg(target_os = "linux")]
        if let Some(chosen) = crate::gtk::folder::choose_without_portal(title) {
            return chosen;
        }
        rfd::FileDialog::new().set_title(title).pick_folder()
    }

    fn pick_files(&self, title: &str, many: bool) -> Vec<PathBuf> {
        #[cfg(target_os = "linux")]
        if let Some(chosen) = crate::gtk::folder::choose_files_without_portal(title, many) {
            return chosen;
        }
        let dialog = rfd::FileDialog::new().set_title(title);
        match many {
            true => dialog.pick_files().unwrap_or_default(),
            false => dialog.pick_file().into_iter().collect(),
        }
    }
}
