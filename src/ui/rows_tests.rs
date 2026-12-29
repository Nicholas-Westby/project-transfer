use super::*;
use egui::{Event, Key, RawInput, Response, pos2, vec2};

/// Runs `add` for `frames` frames in a window 400 points wide. Returns
/// what the last frame made and how many passes that frame took.
pub(super) fn frames<T>(
    ctx: &Context,
    frames: usize,
    mut add: impl FnMut(&mut Ui) -> T,
) -> (T, usize) {
    let mut last = None;
    for _ in 0..frames {
        last = Some(frame(ctx, RawInput::default(), &mut add));
    }
    last.expect("a frame ran")
}

fn frame<T>(ctx: &Context, mut input: RawInput, mut add: impl FnMut(&mut Ui) -> T) -> (T, usize) {
    input.screen_rect = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0)));
    let mut made = None;
    let mut out = ctx.run_ui(input, |ui| made = Some(add(ui)));
    // Nothing is drawn; its font textures are not needed.
    out.textures_delta.clear();
    let passes = out.platform_output.num_completed_passes;
    (made.expect("the frame drew"), passes)
}

fn two(ui: &mut Ui) -> (Response, Response) {
    (ui.button("Cancel"), ui.button("Save"))
}

fn three(ui: &mut Ui) -> (Response, Response) {
    let _ = ui.button("Stop");
    two(ui)
}

/// A row of buttons at the right, and where the right edge is.
fn buttons(ui: &mut Ui, add: fn(&mut Ui) -> (Response, Response)) -> (Response, Response, f32) {
    let edge = ui.max_rect().right();
    let (first, last) = at_right(ui, "buttons", 30.0, add).inner;
    (first, last, edge)
}

#[test]
fn a_row_at_the_right_ends_at_the_edge_and_reads_left_to_right() {
    let ctx = Context::default();
    let ((cancel, save, edge), _) = frames(&ctx, 2, |ui| buttons(ui, two));
    assert!((save.rect.right() - edge).abs() < 0.01, "{:?}", save.rect);
    assert!(cancel.rect.right() < save.rect.left(), "{:?}", cancel.rect);
}

#[test]
fn a_row_seen_for_the_first_time_is_drawn_again_before_it_shows() {
    let ctx = Context::default();
    let ((_, save, edge), passes) = frames(&ctx, 1, |ui| buttons(ui, two));
    assert_eq!(passes, 2, "measured unseen, then drawn in place");
    assert!((save.rect.right() - edge).abs() < 0.01, "{:?}", save.rect);
    let (_, passes) = frames(&ctx, 1, |ui| buttons(ui, two));
    assert_eq!(passes, 1, "its width is known now");
}

#[test]
fn a_row_that_grew_is_drawn_again_in_the_same_frame() {
    let ctx = Context::default();
    frames(&ctx, 2, |ui| buttons(ui, two));
    let ((_, save, edge), passes) = frames(&ctx, 1, |ui| buttons(ui, three));
    assert_eq!(passes, 2);
    assert!((save.rect.right() - edge).abs() < 0.01, "{:?}", save.rect);
}

/// A long name on the left and a button on the right.
fn ends(ui: &mut Ui) -> (Response, Response, f32) {
    let edge = ui.max_rect().right();
    let long = "a name far too long for the room the row has left for it ".repeat(4);
    let row = Ends::new(ui, "title").truncate();
    let (name, delete) = row.show(ui, |ui| ui.button(long), |ui| ui.button("Delete"));
    (name, delete, edge)
}

#[test]
fn the_left_end_gives_way_to_the_right_end() {
    let ctx = Context::default();
    let ((name, delete, edge), _) = frames(&ctx, 2, ends);
    assert!(
        (delete.rect.right() - edge).abs() < 0.01,
        "{:?}",
        delete.rect
    );
    assert!(name.rect.right() < delete.rect.left(), "{:?}", name.rect);
}

/// A sheet goes by how wide what is in it came out the pass before.
#[test]
fn a_right_end_that_grew_makes_nothing_round_it_wider() {
    let ctx = Context::default();
    let widest = |right: fn(&mut Ui) -> (Response, Response)| {
        let mut widest: f32 = 0.0;
        let _ = frames(&ctx, 2, |ui| {
            let row = |ui: &mut Ui| Ends::new(ui, "ends").show(ui, |_| (), right);
            let edge = ui.max_rect().right();
            widest = widest.max(ui.scope(row).response.rect.right() - edge);
        });
        widest
    };
    assert!(widest(two) <= 0.01);
    assert!(widest(three) <= 0.01);
}

#[test]
fn the_left_end_is_centred_beside_a_taller_right_end() {
    let ctx = Context::default();
    let ((name, pull), _) = frames(&ctx, 2, |ui| {
        let tall = ui.spacing().interact_size.y + 8.0;
        let row = Ends::new(ui, "project");
        let pull = |ui: &mut Ui| ui.add_sized([60.0, tall], egui::Button::new("Pull"));
        row.show(ui, |ui| ui.label("seed-catalog"), pull)
    });
    assert_eq!(name.rect.center().y, pull.rect.center().y);
}

#[test]
fn tab_goes_to_the_left_end_first() {
    let ctx = Context::default();
    frames(&ctx, 2, ends);
    let mut input = RawInput::default();
    input.events.push(Event::Key {
        key: Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    });
    frame(&ctx, input, ends);
    let ((name, _, _), _) = frames(&ctx, 1, ends);
    assert_eq!(ctx.memory(|m| m.focused()), Some(name.id));
}

#[test]
fn a_part_made_before_the_right_end_can_end_where_it_starts() {
    let ctx = Context::default();
    let (wide, _) = frames(&ctx, 2, |ui| {
        let wide = width(ui, "tail");
        at_end(ui, "tail", 0.0, |ui| ui.button("Help").rect.width());
        wide
    });
    let (tail, _) = frames(&ctx, 1, |ui| {
        at_end(ui, "tail", 0.0, |ui| ui.button("Help").rect)
    });
    assert_eq!(wide, Some(tail.width()));
}
