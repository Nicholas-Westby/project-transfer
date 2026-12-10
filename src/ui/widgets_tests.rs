use super::*;

#[test]
fn ages_read_like_speech() {
    let now = 10_000_000_000;
    assert_eq!(ago(now, now - 5_000), "just now");
    assert_eq!(ago(now, now - 3 * 60_000), "3 min ago");
    assert_eq!(ago(now, now - 3_600_000), "1 hour ago");
    assert_eq!(ago(now, now - 5 * 3_600_000), "5 hours ago");
    assert_eq!(ago(now, now - 30 * 3_600_000), "yesterday");
    assert_eq!(ago(now, now - 4 * 86_400_000), "4 days ago");
}

#[test]
fn a_time_from_any_clock_never_overflows() {
    assert!(ago(1_700_000_000_000, i64::MIN).ends_with("days ago"));
    assert_eq!(ago(0, i64::MAX), "just now");
}

#[test]
fn a_filled_button_changes_under_the_pointer_and_when_pressed() {
    let ctx = egui::Context::default();
    let mut seen = Vec::new();
    let mut out = ctx.run_ui(Default::default(), |ui| {
        for rest in [Color32::from_rgb(90, 150, 230), Color32::TRANSPARENT] {
            with_fill(ui, rest, |ui| {
                let w = &ui.visuals().widgets;
                seen.push([
                    w.inactive.weak_bg_fill,
                    w.hovered.weak_bg_fill,
                    w.active.weak_bg_fill,
                ]);
            });
        }
    });
    // Nothing draws this frame; its font textures are not needed.
    out.textures_delta.clear();
    for [rest, hover, press] in seen {
        assert!(rest != hover && hover != press && rest != press);
    }
}

/// The size `add` gives its widget at rest, and with the keyboard on it.
fn at_rest_and_focused(add: impl Fn(&mut Ui) -> Response) -> (Vec2, Vec2) {
    let ctx = egui::Context::default();
    crate::ui::theme::install(&ctx);
    let seen = std::cell::Cell::new((Vec2::ZERO, egui::Id::NULL));
    let frame = || {
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let r = add(ui);
            seen.set((r.rect.size(), r.id));
        });
        // Nothing is drawn; its font textures are not needed.
        out.textures_delta.clear();
    };
    frame();
    let (rest, id) = seen.get();
    ctx.memory_mut(|m| m.request_focus(id));
    frame();
    (rest, seen.get().0)
}

#[test]
fn a_button_keeps_its_size_with_the_keyboard_on_it() {
    // A button a point narrower pushes what stands beside it.
    let (rest, focused) = at_rest_and_focused(|ui| ui.button("Cancel"));
    assert_eq!(rest, focused, "a framed button");
    let (rest, focused) = at_rest_and_focused(|ui| primary(ui, "Pair"));
    assert_eq!(rest, focused, "a filled button");
}

#[test]
fn plurals() {
    assert_eq!(plural(1, "file", "files"), "1 file");
    assert_eq!(plural(3, "file", "files"), "3 files");
}
