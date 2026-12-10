use super::*;
use egui::{Color32, Vec2};

/// The button padding outside a menu, and inside it with what its items
/// draw behind them at rest.
fn padding_and_rest_fill() -> (Vec2, Option<(Vec2, Color32)>) {
    let ctx = egui::Context::default();
    crate::ui::theme::install(&ctx);
    let (mut outside, mut inside) = (Vec2::ZERO, None);
    let mut out = ctx.run_ui(Default::default(), |ui| {
        outside = ui.spacing().button_padding;
        let button = ui.button("Sort");
        under(&button, "Sort").open(true).show(|ui| {
            let rest = ui.visuals().widgets.inactive.weak_bg_fill;
            inside = Some((ui.spacing().button_padding, rest));
        });
    });
    // Nothing is drawn; its font textures are not needed.
    out.textures_delta.clear();
    (outside, inside)
}

#[test]
fn a_menu_pads_its_items_as_buttons_are_padded_elsewhere() {
    let (outside, inside) = padding_and_rest_fill();
    let (padding, _) = inside.expect("the menu opened");
    assert_eq!(padding, outside);
}

#[test]
fn a_menu_item_has_no_fill_until_pointed_at_or_chosen() {
    let (_, inside) = padding_and_rest_fill();
    let (_, rest) = inside.expect("the menu opened");
    assert_eq!(rest, Color32::TRANSPARENT);
}
