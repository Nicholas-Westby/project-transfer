//! The bundled fonts, the same in every look.

use super::semibold;
use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

pub fn fonts() -> FontDefinitions {
    let mut f = FontDefinitions::default();
    let add = |f: &mut FontDefinitions, name: &str, bytes: &'static [u8]| {
        f.font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
    };
    add(
        &mut f,
        "inter",
        include_bytes!("../../../assets/fonts/Inter-Regular.ttf"),
    );
    add(
        &mut f,
        "inter-semibold",
        include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf"),
    );
    add(
        &mut f,
        "jetbrains-mono",
        include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf"),
    );
    // egui's own fonts stay behind ours for glyphs Inter lacks, such as ⇄.
    let fallbacks = f.families[&FontFamily::Proportional].clone();
    let chain = |first: &[&str]| {
        let mut v: Vec<String> = first.iter().map(|s| s.to_string()).collect();
        v.extend(fallbacks.iter().cloned());
        v
    };
    let prop = chain(&["inter"]);
    let semi = chain(&["inter-semibold", "inter"]);
    let mono = chain(&["jetbrains-mono"]);
    f.families.insert(FontFamily::Proportional, prop);
    f.families.insert(semibold(), semi);
    f.families.insert(FontFamily::Monospace, mono);
    f
}
