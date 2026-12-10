//! Names in scripts the bundled fonts lack get a font from the system. It
//! asks the computer's own fonts, so it is not run with the rest: run it
//! with `cargo test --test system_fonts -- --ignored` to see it here.

use egui::FontFamily;
use egui::epaint::text::{FallbackRequest, FontProvider};
use egui_system_font_provider::SystemFontProvider;

#[test]
#[ignore = "asks this computer's fonts"]
fn japanese_arabic_and_hindi_names_each_get_a_font() {
    let fonts = SystemFontProvider::new();
    for name in ["山田太郎", "محمد", "राजेश"] {
        let request = FallbackRequest {
            cluster: &name[..name.chars().next().unwrap().len_utf8()],
            family: &FontFamily::Proportional,
        };
        let found = fonts.font_for(&request);
        let font = found.map(|f| f.name);
        println!("{name}: {font:?}");
        assert!(font.is_some(), "no font for {name}");
    }
}
