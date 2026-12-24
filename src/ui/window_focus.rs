//! Whether the window has the keyboard and shows, as the system has it.

use egui::{Context, RawInput};

/// Goes by what the system says of the keyboard now, which eframe asks
/// before each frame, not by the last event. macOS may send none for the
/// window of a copy that was just opened, as after an update. It then
/// counted as behind another one until its user had been in another app and
/// back: a tour stayed paused, and Approve once stayed off.
pub(super) fn ask(input: &mut RawInput) {
    if let Some(has) = input.viewport().focused {
        input.focused = has;
    }
}

/// Whether the window is minimized, or covered where the system says so.
/// eframe draws nothing of it then.
pub(super) fn hidden(ctx: &Context) -> bool {
    ctx.input(|i| {
        let window = i.viewport();
        [window.minimized, window.occluded].contains(&Some(true))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_system_says_now_wins_over_the_last_event() {
        for (event, now, has) in [
            (false, Some(true), true),
            (true, Some(false), false),
            (true, None, true),
            (false, None, false),
        ] {
            let mut input = RawInput {
                focused: event,
                ..Default::default()
            };
            let window = input.viewports.entry(input.viewport_id).or_default();
            window.focused = now;
            ask(&mut input);
            assert_eq!(input.focused, has, "{event} then {now:?}");
        }
    }
}
