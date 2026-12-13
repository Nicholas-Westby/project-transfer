//! The theme picker in Settings: a group a screen reader hears as radio
//! buttons, one card per theme named for it and said to be chosen or not,
//! that the keyboard reaches and chooses with, and that fits the sheet of
//! the smallest window, zoomed too.

mod ui_support;

use egui::Key;
use egui::accesskit::{Live, Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;
use std::sync::Arc;
use ui_support::a11y::focused_name;
use ui_support::{FakeBackend, NoPicker, build, live};

type H = Harness<'static, App>;

fn settings(fake: Arc<FakeBackend>, size: [f32; 2]) -> H {
    let mut h = build(fake, Box::new(NoPicker), size, 1.0, false);
    h.get_by_label("Settings").click_accesskit();
    h.run_ok();
    h
}

fn card<'h>(h: &'h H, name: &'h str) -> egui_kittest::Node<'h> {
    h.get_by_role_and_label(Role::RadioButton, name)
}

#[test]
fn the_picker_lists_every_theme_by_name() {
    let h = settings(FakeBackend::seeded(), [1100.0, 720.0]);
    let group = h.get_by_role_and_label(Role::RadioGroup, "Theme");
    let cards: Vec<_> = group.get_all_by_role(Role::RadioButton).collect();
    let names: Vec<String> = cards
        .iter()
        .map(|c| c.accesskit_node().label().unwrap_or_default())
        .collect();
    // Written out, so a theme renamed or moved by mistake fails here.
    let want = [
        "Dark",
        "Light",
        "Match system",
        "High contrast",
        "Future neon",
        "Legal pad",
        "Blueprint",
        "Green screen",
        "Chalkboard",
        "Cartoon",
        "Whiteboard",
        "Anime",
        "Denim",
        "Nature",
        "Bubbles",
    ];
    assert_eq!(names, want);
}

#[test]
fn the_chosen_theme_is_said_to_be_chosen_and_no_other() {
    for choice in ThemeChoice::ALL {
        let name = choice.name();
        let fake = FakeBackend::seeded();
        fake.update(|s| s.me.theme = choice);
        let h = settings(fake, [1100.0, 720.0]);
        for other in ThemeChoice::ALL {
            let other_name = other.name();
            let said = card(&h, other_name).accesskit_node().toggled();
            let want = match other == choice {
                true => Toggled::True,
                false => Toggled::False,
            };
            assert_eq!(said, Some(want), "with {name} chosen, {other_name}");
        }
    }
}

#[test]
fn the_keyboard_moves_between_the_cards_and_chooses_one() {
    let fake = FakeBackend::seeded();
    let mut h = settings(fake.clone(), [1100.0, 720.0]);
    card(&h, "Dark").focus();
    h.run_ok();
    assert_eq!(focused_name(&h), "Dark");
    h.key_press(Key::ArrowRight);
    h.run_ok();
    assert_eq!(focused_name(&h), "Light", "an arrow moves to the next card");
    h.key_press(Key::Tab);
    h.run_ok();
    assert_eq!(focused_name(&h), "Match system", "so does Tab");
    // Only moving: nothing is chosen until Space or Enter.
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    h.key_press(Key::Space);
    h.run_ok();
    h.key_press(Key::ArrowRight);
    h.run_ok();
    assert_eq!(focused_name(&h), "High contrast");
    h.key_press(Key::Enter);
    h.run_ok();
    let chosen: Vec<_> = fake
        .actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::SetTheme(t) => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(chosen, [ThemeChoice::System, ThemeChoice::HighContrast]);
}

#[test]
fn choosing_a_theme_with_the_keyboard_shows_it_and_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let (core, mut h) = live(dir.path());
    h.get_by_label("Settings").click_accesskit();
    h.run_ok();
    card(&h, "High contrast").focus();
    h.run_ok();
    h.key_press(Key::Space);
    h.run_ok();
    core.settle();
    h.run_ok();
    h.run_ok();
    let chosen = card(&h, "High contrast").accesskit_node().toggled();
    assert_eq!(chosen, Some(Toggled::True));
    assert_eq!(
        card(&h, "Dark").accesskit_node().toggled(),
        Some(Toggled::False)
    );
    // The window shows it: High contrast's ground is black.
    let fill = h.ctx.global_style().visuals.panel_fill;
    assert_eq!(fill, egui::Color32::BLACK);
    let said = h.get_by_label_contains("Switched to the high contrast theme.");
    assert_eq!(said.accesskit_node().live(), Live::Polite);
}

/// The ground each theme shows, pinned. Match system shows Dark's or
/// Light's, as the computer is.
const GROUNDS: [(ThemeChoice, u32); 14] = [
    (ThemeChoice::Dark, 0x101621),
    (ThemeChoice::Light, 0xEDF2FA),
    (ThemeChoice::HighContrast, 0x000000),
    (ThemeChoice::FutureNeon, 0x09091D),
    (ThemeChoice::LegalPad, 0xFAECAF),
    (ThemeChoice::Blueprint, 0x0B3057),
    (ThemeChoice::GreenScreen, 0x020D0B),
    (ThemeChoice::Chalkboard, 0x132C29),
    (ThemeChoice::Cartoon, 0xFFF4DE),
    (ThemeChoice::Whiteboard, 0xEDF0FA),
    (ThemeChoice::Anime, 0xE8E4FF),
    (ThemeChoice::Denim, 0x101E34),
    (ThemeChoice::Nature, 0xE3EEDC),
    (ThemeChoice::Bubbles, 0x090F27),
];

fn ground(choice: ThemeChoice) -> egui::Color32 {
    let pinned = GROUNDS.iter().find(|(c, _)| *c == choice);
    let (_, hex) = pinned.unwrap_or_else(|| panic!("no ground pinned for {choice:?}"));
    let [r, g, b] = [16, 8, 0].map(|s| (hex >> s) as u8);
    egui::Color32::from_rgb(r, g, b)
}

#[test]
fn every_theme_shows_its_own_ground() {
    for choice in ThemeChoice::ALL {
        let fake = FakeBackend::seeded();
        fake.update(|s| s.me.theme = choice);
        let mut h = build(fake, Box::new(NoPicker), [900.0, 600.0], 1.0, false);
        h.run_ok();
        let fill = h.ctx.global_style().visuals.panel_fill;
        if choice == ThemeChoice::System {
            let either = [ground(ThemeChoice::Dark), ground(ThemeChoice::Light)];
            assert!(either.contains(&fill), "Match system shows {fill:?}");
        } else {
            assert_eq!(fill, ground(choice), "{choice:?}");
        }
    }
    let mut grounds: Vec<_> = GROUNDS.iter().map(|(_, hex)| *hex).collect();
    grounds.sort();
    grounds.dedup();
    assert_eq!(grounds.len(), GROUNDS.len(), "each ground is a theme's own");
}

#[test]
fn the_picker_fits_the_settings_sheet_of_the_smallest_window_zoomed_too() {
    // The smallest window, and the same at 200 percent text, which lays
    // out as one half as large.
    for size in [[900.0, 600.0], [450.0, 300.0]] {
        let h = settings(FakeBackend::seeded(), size);
        let layer = h.ctx.memory(|m| m.top_modal_layer());
        let layer = layer.expect("Settings is open");
        let sheet = h.ctx.memory(|m| m.area_rect(layer.id)).expect("drawn");
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
        assert!(
            window.contains_rect(sheet),
            "at {size:?} the sheet is at {sheet:?}"
        );
        for choice in ThemeChoice::ALL {
            let name = choice.name();
            let r = card(&h, name).rect();
            assert!(
                r.left() >= sheet.left() && r.right() <= sheet.right(),
                "at {size:?} {name} at {r:?} runs out of the sheet at {sheet:?}"
            );
        }
    }
}
