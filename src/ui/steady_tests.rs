use super::*;
use egui::{Context, RawInput, Rect, pos2, vec2};

/// How tall what `draw` draws is, in a window as wide as `wide`.
fn drawn(ctx: &Context, wide: f32, draw: impl Fn(&mut Ui)) -> f32 {
    let mut tall = 0.0;
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(wide, 600.0))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let top = ui.cursor().top();
        draw(ui);
        tall = ui.cursor().top() - top;
    });
    out.textures_delta.clear();
    tall
}

#[test]
fn a_part_is_never_less_tall_than_while_the_other_copy_was_read() {
    let ctx = Context::default();
    let part = |wide, of, needs| {
        drawn(&ctx, wide, |ui| {
            super::part(ui, "part", of, |ui| ui.add_space(needs));
        })
    };
    // The copies were there at once.
    assert_eq!(part(500.0, (1, false), 20.0), 20.0);
    assert_eq!(part(500.0, (2, true), 40.0), 40.0);
    assert_eq!(part(500.0, (2, false), 25.0), 40.0);
    assert_eq!(part(500.0, (2, false), 60.0), 60.0);
    assert_eq!(part(500.0, (2, false), 25.0), 40.0);
    // In a window of another size, and for the next file.
    assert_eq!(part(700.0, (2, false), 25.0), 25.0);
    assert_eq!(part(500.0, (3, false), 25.0), 25.0);
}

#[test]
fn a_body_stays_as_tall_while_the_next_file_is_read() {
    let ctx = Context::default();
    let body = |loads, room, needs| {
        drawn(&ctx, 500.0, |ui| {
            super::body(ui, "body", (loads, room), |ui| ui.add_space(needs));
        })
    };
    // Nothing was in sight before it.
    assert_eq!(body(true, 400.0, 20.0), 20.0);
    assert_eq!(body(false, 400.0, 300.0), 300.0);
    for _ in 0..3 {
        assert_eq!(body(true, 400.0, 20.0), 300.0);
    }
    // The window got lower.
    assert_eq!(body(true, 200.0, 20.0), 200.0);
    assert_eq!(body(false, 400.0, 90.0), 90.0);
    assert_eq!(body(true, 400.0, 20.0), 90.0);
    // Closed for a moment, and opened again.
    drawn(&ctx, 500.0, |_| ());
    assert_eq!(body(true, 400.0, 20.0), 20.0);
}
