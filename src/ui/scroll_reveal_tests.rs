use super::*;
use crate::ui::scroll::show;
use crate::ui::scroll::tests::{VIEW, after, frame, key, press};
use egui::{
    Context, Event, Key, Modifiers, PointerButton, Response, ScrollArea, TextEdit, pos2, vec2,
};

/// Thirty buttons in an area that shows about four; returns them all.
/// A click gives one the keyboard, as it does a text field or a row.
fn buttons(ui: &mut Ui) -> Vec<Response> {
    let area = ScrollArea::vertical().max_height(VIEW);
    let button = |ui: &mut Ui, n: usize| {
        let r = ui.button(format!("Button {n}"));
        if r.clicked_by(PointerButton::Primary) {
            r.request_focus();
        }
        r
    };
    show(ui, area, |ui| (0..30).map(|n| button(ui, n)).collect()).inner
}

fn focused(ctx: &Context, all: &[Response]) -> Option<usize> {
    let id = ctx.memory(|m| m.focused())?;
    all.iter().position(|r| r.id == id)
}

/// Whether all of `r` shows.
fn in_sight(r: &Response) -> bool {
    r.interact_rect.height() >= r.rect.height() - 0.01
}

#[test]
fn tab_brings_each_control_into_view() {
    let ctx = Context::default();
    after(&ctx, vec![], buttons);
    for n in 0..30 {
        let all = after(&ctx, press(Key::Tab), buttons);
        assert_eq!(focused(&ctx, &all), Some(n));
        assert!(in_sight(&all[n]), "button {n} at {:?}", all[n].rect);
    }
    // And back up.
    let back = vec![key(Key::Tab, Modifiers::SHIFT)];
    for n in (0..29).rev() {
        let all = after(&ctx, back.clone(), buttons);
        assert_eq!(focused(&ctx, &all), Some(n));
        assert!(in_sight(&all[n]), "button {n} at {:?}", all[n].rect);
    }
}

#[test]
fn a_click_leaves_a_control_half_in_sight_where_it_is() {
    let ctx = Context::default();
    let all = after(&ctx, vec![], buttons);
    let cut = |r: &&Response| !in_sight(r) && r.interact_rect.height() > 2.0;
    let cut = all
        .iter()
        .find(cut)
        .expect("a button the edge cuts")
        .clone();
    let at = cut.interact_rect.center();
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(&ctx, vec![Event::PointerMoved(at)], buttons);
    frame(&ctx, vec![button(true)], buttons);
    let all = after(&ctx, vec![button(false)], buttons);
    let now = all.iter().find(|r| r.id == cut.id).unwrap();
    let has = ctx.memory(|m| m.focused());
    assert_eq!(has, Some(cut.id), "the click gives it the keyboard");
    assert_eq!(now.rect, cut.rect);
}

/// An area of buttons inside a taller one; returns the inner buttons.
fn nested(ui: &mut Ui) -> Vec<Response> {
    let outer = ScrollArea::vertical().max_height(VIEW).id_salt("outer");
    show(ui, outer, |ui| {
        ui.add_space(150.0);
        let inner = ScrollArea::vertical().max_height(60.0).id_salt("inner");
        let all = show(ui, inner, |ui| {
            (0..20).map(|n| ui.button(format!("Button {n}"))).collect()
        });
        ui.add_space(150.0);
        all.inner
    })
    .inner
}

#[test]
fn a_control_in_an_area_inside_another_comes_into_view_in_both() {
    let ctx = Context::default();
    after(&ctx, vec![], nested);
    let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, VIEW));
    for n in 0..20 {
        let all = after(&ctx, press(Key::Tab), nested);
        assert_eq!(focused(&ctx, &all), Some(n));
        assert!(in_sight(&all[n]), "button {n} at {:?}", all[n].rect);
        assert!(window.contains_rect(all[n].interact_rect), "button {n}");
    }
}

/// A button under an area whose content, scrolled, reaches down over it.
fn beside(ui: &mut Ui) -> (Vec<Response>, Response) {
    let all = buttons(ui);
    (all, ui.button("Below"))
}

#[test]
fn a_control_outside_the_area_does_not_move_it() {
    let ctx = Context::default();
    let (all, below) = after(&ctx, vec![], beside);
    let top = all[0].rect.top();
    below.request_focus();
    let (all, below) = after(&ctx, vec![], beside);
    assert!(below.has_focus());
    let under = all.iter().any(|r| r.rect.contains(below.rect.center()));
    assert!(
        under,
        "the area's content reaches down over it, out of sight"
    );
    assert_eq!(all[0].rect.top(), top);
}

/// Two buttons with text under each, the second past what shows; returns
/// the buttons and the last line of each text.
fn explained(ui: &mut Ui) -> [Response; 4] {
    let area = ScrollArea::vertical().max_height(VIEW);
    let text = |ui: &mut Ui, what: &str| {
        ui.label(format!("{what} line 1"));
        ui.label(format!("{what} line 2"))
    };
    show(ui, area, |ui| {
        let first = ui.button("First");
        let first_text = text(ui, "First");
        ui.add_space(200.0);
        let second = ui.button("Second");
        let second_text = text(ui, "Second");
        [first, first_text, second, second_text]
    })
    .inner
}

#[test]
fn a_control_comes_into_view_with_the_text_under_it() {
    let ctx = Context::default();
    after(&ctx, vec![], explained);
    after(&ctx, press(Key::Tab), explained);
    let [_, _, second, text] = after(&ctx, press(Key::Tab), explained);
    assert!(second.has_focus());
    assert!(in_sight(&second) && in_sight(&text), "{:?}", text.rect);
    // And back: the first, with what is between it and the top.
    let back = vec![key(Key::Tab, Modifiers::SHIFT)];
    let [first, text, ..] = after(&ctx, back, explained);
    assert!(first.has_focus());
    assert!(in_sight(&first) && in_sight(&text));
    assert_eq!(first.rect.top(), 0.0);
}

#[test]
fn what_comes_with_a_control_is_the_text_up_to_the_stops_around_it() {
    let at = Rangef::new(200.0, 220.0);
    let all = Rangef::new(0.0, 1000.0);
    let room = |min: f32, max: f32| Rangef::new(min - ROOM, max + ROOM);
    for (before, after, want) in [
        // Stops right above and below: only the control.
        (Some(196.0), Some(224.0), room(200.0, 220.0)),
        // Text under it, up to the next stop.
        (Some(196.0), Some(260.0), Rangef::new(192.0, 260.0)),
        // More text than fits: what is under it first, and it stays.
        (Some(100.0), Some(900.0), Rangef::new(192.0, 292.0)),
        (Some(100.0), Some(224.0), Rangef::new(128.0, 228.0)),
        // The first and the last control: to the content's ends.
        (None, Some(224.0), Rangef::new(128.0, 228.0)),
        (Some(196.0), None, Rangef::new(192.0, 292.0)),
        // A stop made before it but under it, or after it but above.
        (Some(400.0), Some(100.0), room(200.0, 220.0)),
    ] {
        let got = stretch(100.0, at, before, after, all);
        assert_eq!(got, want, "{before:?} {after:?}");
    }
    // An area lower than the control still gets all of the control.
    assert_eq!(stretch(20.0, at, None, None, all), room(200.0, 220.0));
}

/// A text box of forty lines in an area that shows three of them, in a
/// taller area of controls; returns what the box's area shows.
fn boxed(ui: &mut Ui, text: &mut String) -> (Response, Rect) {
    let outer = ScrollArea::vertical().max_height(VIEW).id_salt("outer");
    show(ui, outer, |ui| {
        let _ = ui.button("Above");
        ui.add_space(300.0);
        let inner = ScrollArea::vertical().max_height(60.0).id_salt("inner");
        let inner = show(ui, inner, |ui| ui.add(TextEdit::multiline(text)));
        ui.add_space(300.0);
        (inner.inner, inner.inner_rect)
    })
    .inner
}

#[test]
fn of_a_text_box_taller_than_its_own_area_what_shows_comes_into_view() {
    let ctx = Context::default();
    let mut text = "a line\n".repeat(40);
    after(&ctx, vec![], |ui| boxed(ui, &mut text));
    after(&ctx, press(Key::Tab), |ui| boxed(ui, &mut text));
    let (edit, shows) = after(&ctx, press(Key::Tab), |ui| boxed(ui, &mut text));
    assert!(edit.has_focus());
    assert!(
        edit.rect.height() > VIEW,
        "the box is taller than either area"
    );
    assert!(shows.top() >= 0.0 && shows.bottom() <= VIEW, "{shows:?}");
}
