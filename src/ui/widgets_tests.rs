use super::*;
use crate::ui::theme::Paint;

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
        let clear = Paint {
            fill: Color32::TRANSPARENT,
            text: Color32::GRAY,
        };
        let pal = Palette::of(ui.ctx());
        for paint in [pal.primary, pal.row, clear] {
            with_fill(ui, paint, |ui| {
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

/// How many of `shape`'s parts are blurred: glows.
fn glows(shape: &egui::Shape) -> usize {
    match shape {
        egui::Shape::Vec(v) => v.iter().map(glows).sum(),
        egui::Shape::Rect(r) => usize::from(r.blur_width > 0.0),
        _ => 0,
    }
}

/// A filled button that is off gets nothing of what its look draws under
/// one: a glow would say it is lit.
#[test]
fn a_filled_button_that_is_off_has_no_glow() {
    let ctx = egui::Context::default();
    crate::ui::theme::apply(&ctx, crate::model::ThemeChoice::FutureNeon);
    let drawn = |enabled: bool| {
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let paint = Palette::of(ui.ctx()).primary;
            glowing(ui, paint, |ui| {
                ui.add_enabled(enabled, egui::Button::new("Push"))
            });
        });
        // No frame is drawn: its textures go nowhere.
        out.textures_delta.clear();
        out.shapes.iter().map(|c| glows(&c.shape)).sum::<usize>()
    };
    // A theme shows from the frame after it is applied.
    drawn(true);
    assert!(drawn(true) > 0, "a button that is on glows");
    assert_eq!(drawn(false), 0, "a button that is off does not");
}

/// The fills of `shape`'s rectangles.
fn fills(shape: &egui::Shape, out: &mut Vec<Color32>) {
    match shape {
        egui::Shape::Vec(v) => v.iter().for_each(|s| fills(s, out)),
        egui::Shape::Rect(r) => out.push(r.fill),
        _ => {}
    }
}

/// Where a look colours tags apart from badges, as Cartoon has green
/// beside lavender, a tag that only names takes the tag's fill and a badge
/// that says more when opened keeps the badge's.
#[test]
fn a_tag_and_a_badge_each_take_their_own_fill() {
    let ctx = egui::Context::default();
    crate::ui::theme::apply(&ctx, crate::model::ThemeChoice::Cartoon);
    let drawn = |add: &dyn Fn(&mut Ui)| {
        let mut out = ctx.run_ui(Default::default(), |ui| add(ui));
        // No frame is drawn: its textures go nowhere.
        out.textures_delta.clear();
        let mut all = Vec::new();
        out.shapes.iter().for_each(|c| fills(&c.shape, &mut all));
        all
    };
    // A theme shows from the frame after it is applied.
    drawn(&|_| {});
    let pal = Palette::of(&ctx);
    assert_ne!(
        pal.tag.fill, pal.badge.fill,
        "Cartoon colours the two apart"
    );
    let tag = drawn(&|ui| {
        badge(ui, "Shared");
    });
    assert!(tag.contains(&pal.tag.fill), "a tag is filled {tag:?}");
    let more = drawn(&|ui| {
        crate::ui::tips::badge(ui, "Primary", "Commands run in the primary folder.");
    });
    assert!(more.contains(&pal.badge.fill), "a badge is filled {more:?}");
}
