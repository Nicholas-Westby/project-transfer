use super::*;
use crate::viewer::text::{Body, decode};
use egui::{
    Event, Modifiers, MouseWheelSource, MouseWheelUnit, RawInput, Rect, TouchPhase, pos2, vec2,
};

pub fn body(lines: usize, word: &str) -> String {
    (0..lines).map(|i| format!("{word} {i}\n")).collect()
}

fn text(lines: usize, word: &str) -> Text {
    let body = body(lines, word);
    match decode(body.as_bytes(), body.len() as u64) {
        Body::Text(t) => t,
        Body::Binary => unreachable!(),
    }
}

/// Runs one frame of `draw` in an 800 by 600 window with `events`.
pub fn frame(ctx: &egui::Context, events: Vec<Event>, draw: impl FnMut(&mut Ui)) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
        events,
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, draw);
    // Nothing is painted, so the font textures are never needed.
    out.textures_delta.clear();
}

/// The wheel turned with the pointer at `x`, halfway down.
pub fn wheel(x: f32) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos2(x, 300.0)),
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -300.0),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        },
    ]
}

#[test]
fn one_copy_scrolls_on_its_own_and_stays_there_as_its_lines_are_laid_out_anew() {
    let only = text(1_000, &"many words ".repeat(20));
    let ctx = egui::Context::default();
    let top = |events, wrap| {
        let one = One {
            text: &only,
            name: "a here",
            opened: 7,
            wrap,
        };
        frame(&ctx, events, |ui| single(ui, &one, 500.0));
        // The wheel goes on for a moment.
        (0..60).for_each(|_| frame(&ctx, vec![], |ui| single(ui, &one, 500.0)));
        let mut top = None;
        frame(&ctx, vec![], |ui| top = top_of(ui, 7));
        top
    };
    assert_eq!(top(vec![], true), None);
    let wrapped = top(wheel(300.0), true);
    assert!(wrapped.is_some());
    assert_eq!(top(vec![], false), wrapped);
    assert_eq!(top(vec![], true), wrapped);
}
