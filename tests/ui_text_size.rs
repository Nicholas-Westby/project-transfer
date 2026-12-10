//! Text size: a choice in Settings, kept with the settings and applied at
//! start; the zoom keys change it too, and what they leave is kept.

mod ui_support;

use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::model::TextSize;
use project_transfer::ui::App;
use ui_support::{FakeBackend, ui_harness};

type H = Harness<'static, App>;

fn zoom(h: &H) -> f32 {
    h.ctx.zoom_factor()
}

#[test]
fn settings_offer_text_sizes_that_apply_at_once_and_are_kept() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Settings").click();
    h.run();
    for size in ["100%", "125%", "150%", "200%"] {
        h.get_by_label(size);
    }
    h.get_by_label("150%").click();
    h.run();
    assert_eq!(fake.actions(), [Action::SetTextSize(TextSize(150))]);
    // As the theme does: it applies once the settings have it.
    fake.update(|s| s.me.text_size = TextSize(150));
    h.run();
    assert_eq!(zoom(&h), 1.5);
}

#[test]
fn the_app_starts_at_the_text_size_kept() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.me.text_size = TextSize(150));
    let h = ui_harness(fake);
    assert_eq!(zoom(&h), 1.5);
}

#[test]
fn what_the_zoom_keys_leave_is_kept() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Plus);
    h.run();
    assert_eq!(zoom(&h), 1.1);
    assert_eq!(fake.actions(), [Action::SetTextSize(TextSize(110))]);
    // Before the settings have it, and once they do, the size stays.
    h.run();
    assert_eq!(zoom(&h), 1.1);
    fake.update(|s| s.me.text_size = TextSize(110));
    h.run();
    assert_eq!(zoom(&h), 1.1);
    assert_eq!(fake.actions().len(), 1, "{:?}", fake.actions());
}

#[test]
fn help_says_how_to_change_the_text_size() {
    let mut h = ui_harness(FakeBackend::seeded());
    h.get_by_label("Help").click();
    h.run();
    h.get_by_label("Keyboard, screen readers and text size")
        .click();
    h.run();
    h.get_by_label("Text size");
    h.get_by_label_contains("and 0 to go back to 100 percent");
}

#[test]
fn quick_presses_of_the_zoom_keys_never_jump_back() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    for _ in 0..3 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Plus);
        h.run();
    }
    let end = zoom(&h);
    assert!(end > 1.25, "{end}");
    // The settings catch up one press at a time.
    let sizes: Vec<TextSize> = fake
        .actions()
        .into_iter()
        .map(|a| match a {
            Action::SetTextSize(t) => t,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(sizes.len(), 3, "{sizes:?}");
    for size in sizes {
        fake.update(|s| s.me.text_size = size);
        for _ in 0..2 {
            h.run();
            assert_eq!(zoom(&h), end, "once the settings have {size:?}");
        }
    }
}
