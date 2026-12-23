use super::*;
use egui::accesskit::Node;
use egui::{Context, Modifiers, RawInput, Rect, pos2};

pub(in crate::ui) const VIEW: f32 = 100.0;

pub(in crate::ui) fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// One frame with `events`, in a window 400 by 300.
pub(in crate::ui) fn frame<T>(
    ctx: &Context,
    events: Vec<Event>,
    mut add: impl FnMut(&mut Ui) -> T,
) -> T {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))),
        events,
        ..Default::default()
    };
    let mut made = None;
    let mut out = ctx.run_ui(input, |ui| made = Some(add(ui)));
    // Nothing is drawn; its font textures are not needed.
    out.textures_delta.clear();
    made.expect("the frame drew")
}

/// `events`, then the frames things take to come to rest.
pub(in crate::ui) fn after<T>(
    ctx: &Context,
    events: Vec<Event>,
    mut add: impl FnMut(&mut Ui) -> T,
) -> T {
    frame(ctx, events, &mut add);
    frame(ctx, vec![], &mut add);
    frame(ctx, vec![], &mut add)
}

pub(in crate::ui) fn press(k: Key) -> Vec<Event> {
    vec![key(k, Modifiers::NONE)]
}

/// A hundred lines of text in an area that shows five; returns the area,
/// and in it where the first line's top is.
fn lines(ui: &mut Ui) -> ScrollAreaOutput<f32> {
    let area = ScrollArea::vertical().max_height(VIEW);
    text(ui, "lines", "Lines to read", area, |ui| {
        let tops: Vec<f32> = (0..100)
            .map(|n| ui.label(format!("Line {n}")).rect.top())
            .collect();
        tops[0]
    })
}

fn offset(ctx: &Context, events: Vec<Event>) -> f32 {
    after(ctx, events, lines).state.clamped_offset().y
}

#[test]
fn text_with_more_than_shows_is_a_stop_and_the_keys_scroll_it() {
    let ctx = Context::default();
    after(&ctx, vec![], lines);
    assert_eq!(offset(&ctx, press(Key::Tab)), 0.0);
    let out = after(&ctx, vec![], lines);
    let stop = ctx.memory(|m| m.focused()).expect("the text is a stop");
    let page = out.inner_rect.height() - LINE;
    let most = out.content_size.y - out.inner_rect.height();
    let shift_space = vec![key(Key::Space, Modifiers::SHIFT)];
    for (events, want) in [
        (press(Key::ArrowDown), LINE),
        (press(Key::ArrowDown), 2.0 * LINE),
        (press(Key::ArrowUp), LINE),
        (press(Key::PageDown), LINE + page),
        (press(Key::Space), LINE + 2.0 * page),
        (shift_space, LINE + page),
        (press(Key::PageUp), LINE),
        (press(Key::End), most),
        (press(Key::ArrowDown), most),
        (press(Key::Home), 0.0),
        (press(Key::ArrowUp), 0.0),
    ] {
        let at = offset(&ctx, events.clone());
        assert!((at - want).abs() < 0.01, "{events:?}: {at}, not {want}");
        // The arrows scroll; they don't take the keyboard elsewhere.
        assert_eq!(ctx.memory(|m| m.focused()), Some(stop));
    }
}

#[test]
fn a_key_shows_what_it_scrolled_to_in_the_next_frame() {
    let ctx = Context::default();
    after(&ctx, vec![], lines);
    after(&ctx, press(Key::Tab), lines);
    frame(&ctx, press(Key::PageDown), lines);
    // Nothing asks for a frame after this one: it has to be right.
    let out = frame(&ctx, vec![], lines);
    let page = out.inner_rect.height() - LINE;
    assert_eq!(out.state.clamped_offset().y, page);
    assert_eq!(out.inner, -page, "the text moved up");
}

#[test]
fn text_that_all_shows_is_no_stop() {
    let ctx = Context::default();
    let few = |ui: &mut Ui| {
        let area = ScrollArea::vertical().max_height(VIEW);
        text(ui, "few", "Lines to read", area, |ui| ui.label("One line"));
    };
    after(&ctx, vec![], few);
    after(&ctx, press(Key::Tab), few);
    assert_eq!(ctx.memory(|m| m.focused()), None);
}

#[test]
fn a_key_with_command_or_alt_held_is_not_the_texts() {
    let ctx = Context::default();
    after(&ctx, vec![], lines);
    after(&ctx, press(Key::Tab), lines);
    for held in [Modifiers::COMMAND, Modifiers::ALT, Modifiers::CTRL] {
        let at = offset(&ctx, vec![key(Key::ArrowDown, held)]);
        assert_eq!(at, 0.0, "{held:?}");
    }
}

/// Three hundred rows 18 high and 900 wide, in an area 100 high that
/// scrolls both ways; returns the rows drawn and the area's offset.
fn rows(ui: &mut Ui) -> (Range<usize>, Vec2) {
    let area = ScrollArea::both().max_height(VIEW).max_width(200.0);
    // egui counts a row as its height and the spacing under it.
    ui.spacing_mut().item_spacing.y = 0.0;
    let out = text_rows(
        ui,
        "rows",
        "Rows to read",
        area,
        (18.0, 300),
        |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for _ in range.clone() {
                ui.allocate_exact_size(vec2(900.0, 18.0), Sense::hover());
            }
            range
        },
    );
    (out.inner, out.state.clamped_offset())
}

#[test]
fn rows_scroll_by_a_row_and_sideways_too() {
    let ctx = Context::default();
    after(&ctx, vec![], rows);
    after(&ctx, press(Key::Tab), rows);
    assert!(ctx.memory(|m| m.focused()).is_some(), "the rows are a stop");
    let (drawn, at) = after(&ctx, press(Key::ArrowDown), rows);
    assert_eq!((drawn.start, at), (1, vec2(0.0, 18.0)));
    let (_, at) = after(&ctx, press(Key::ArrowRight), rows);
    assert_eq!(at, vec2(18.0, 18.0));
    let (_, at) = after(&ctx, press(Key::ArrowLeft), rows);
    assert_eq!(at, vec2(0.0, 18.0));
    let (drawn, _) = after(&ctx, press(Key::End), rows);
    assert_eq!(drawn.end, 300);
    let (drawn, at) = after(&ctx, press(Key::Home), rows);
    assert_eq!((drawn.start, at), (0, Vec2::ZERO));
}

/// Text that scrolls, under a tall gap, in an area of controls.
fn text_in_controls(ui: &mut Ui) -> (f32, Rect) {
    let outer = ScrollArea::vertical().max_height(VIEW).id_salt("outer");
    let out = show(ui, outer, |ui| {
        let _ = ui.button("Above");
        ui.add_space(300.0);
        let inner = ScrollArea::vertical().max_height(60.0);
        let inner = text(ui, "inner", "Lines to read", inner, |ui| {
            for n in 0..40 {
                ui.label(format!("Line {n}"));
            }
        });
        ui.add_space(300.0);
        inner.inner_rect
    });
    (out.state.clamped_offset().y, out.inner)
}

#[test]
fn text_that_takes_the_keyboard_comes_into_view_in_the_area_it_is_in() {
    let ctx = Context::default();
    after(&ctx, vec![], text_in_controls);
    after(&ctx, press(Key::Tab), text_in_controls);
    let (at, shows) = after(&ctx, press(Key::Tab), text_in_controls);
    assert!(at > 0.0, "the area of controls scrolled");
    assert!(shows.top() >= 0.0 && shows.bottom() <= VIEW, "{shows:?}");
}

/// What a screen reader hears of the text called `name` that `add` draws.
fn told<T>(ctx: &Context, name: &str, mut add: impl FnMut(&mut Ui) -> T) -> Node {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))),
        ..Default::default()
    };
    let full = ctx.run_ui(input, |ui| {
        add(ui);
    });
    let update = full.platform_output.accesskit_update.expect("a tree");
    let mut nodes = update.nodes.into_iter().map(|(_, node)| node);
    let node = nodes.find(|n| n.label() == Some(name));
    node.expect("the text's node")
}

#[test]
fn text_scrolled_sideways_is_told_to_be_where_it_was() {
    let ctx = Context::default();
    ctx.enable_accesskit();
    after(&ctx, vec![], rows);
    after(&ctx, press(Key::Tab), rows);
    let before = told(&ctx, "Rows to read", rows).bounds();
    for _ in 0..12 {
        after(&ctx, press(Key::ArrowRight), rows);
    }
    let (_, at) = after(&ctx, vec![], rows);
    assert_eq!(at.x, 12.0 * 18.0, "more than it is wide");
    assert_eq!(told(&ctx, "Rows to read", rows).bounds(), before);
}

#[test]
fn a_screen_reader_hears_text_that_scrolls_as_a_scroll_view_it_can_scroll() {
    let ctx = Context::default();
    ctx.enable_accesskit();
    after(&ctx, vec![], lines);
    let node = told(&ctx, "Lines to read", lines);
    assert_eq!(node.role(), Role::ScrollView);
    assert!(node.supports_action(Action::ScrollDown) && node.supports_action(Action::Focus));
    let bounds = node.bounds().expect("where it is");
    assert_eq!((bounds.y0, bounds.y1), (0.0, f64::from(VIEW)));
    assert!(!node.children().is_empty(), "its lines are inside it");
}
