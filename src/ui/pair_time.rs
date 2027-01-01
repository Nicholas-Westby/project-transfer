//! How long a pairing waits for this computer's user, and a button that
//! gives them more time, as often as they need it.

use super::{said, widgets};
use crate::core::Action;
use crate::transfer::projects::now_ms;
use egui::Ui;
use std::time::Duration;

/// How near the end a screen reader is told, once.
const SOON: Duration = Duration::from_secs(30);

/// "1:42": minutes and seconds.
pub fn clock(left: Duration) -> String {
    let s = left.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

/// What is left of a wait that ends at `by_ms`.
pub fn left(by_ms: i64) -> Duration {
    Duration::from_millis(u64::try_from(by_ms - now_ms()).unwrap_or(0))
}

/// "<what> ends in 1:42 unless you answer." and More time, for a wait that
/// ends at `by_ms`. Some(MorePairTime) once More time is pressed. Draws
/// again every second while it shows.
pub fn line(ui: &mut Ui, what: &str, by_ms: Option<i64>) -> Option<Action> {
    let left = left(by_ms?);
    let mut more = false;
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        let text = format!("{what} ends in {} unless you answer.", clock(left));
        widgets::muted(ui, text);
        more = ui.button("More time").clicked();
    });
    // The count changes every second, which a screen reader would say
    // each time: this line, said once, tells it instead.
    if left <= SOON {
        let r = widgets::caution(ui, "Less than 30 seconds left to answer.");
        said::polite(ui, &r);
    }
    ui.ctx().request_repaint_after(Duration::from_secs(1));
    more.then_some(Action::MorePairTime)
}
