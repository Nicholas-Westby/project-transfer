//! Saying why the app can't open. A launcher shows neither a panic nor the
//! log, so the app would just seem not to open. A dialog says it, and the
//! log. On Linux the dialog is GTK's, looked up as the app runs
//! (`gtk::dialog`), so building needs no GTK and the app runs without it.

/// Shows `headline` and `detail` until the dialog is closed. A `command` to
/// run, which `detail` ends with, gets a button that copies it.
pub(crate) fn say(headline: &str, detail: &str, command: Option<&str>) {
    tracing::error!("{headline}. {}", detail.replace("\n\n", " "));
    if !dialog(headline, detail, command) {
        tracing::warn!("no dialog could say so: GTK 3 is missing or couldn't reach the display");
    }
}

#[cfg(target_os = "linux")]
fn dialog(headline: &str, detail: &str, command: Option<&str>) -> bool {
    crate::gtk::dialog::show(headline, detail, command)
}

/// Only on Linux is there a command to run.
#[cfg(not(target_os = "linux"))]
fn dialog(headline: &str, detail: &str, _command: Option<&str>) -> bool {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(headline)
        .set_description(detail)
        .show();
    true
}
