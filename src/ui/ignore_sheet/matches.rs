use super::Hit;
use crate::ui::preview::file_count;
use crate::ui::preview_view::{self, Lists, ticks};
use crate::ui::theme::Palette;
use crate::ui::widgets::plural;
use egui::{Label, RichText, Ui};

/// What a usable pattern leaves out of `these`, under each project's name
/// in a batch, and anything it would leave exposed.
pub(super) fn leaves_out(ui: &mut Ui, hits: &[Hit], these: &str) {
    let pal = Palette::of(ui.ctx());
    for h in hits {
        for r in &h.effect.still_replaced {
            let what = if r.was_folder { "folder" } else { "file" };
            let by = r.by.strip_prefix("a ").unwrap_or(&r.by);
            let at = match &h.name {
                Some(name) => format!("In {name}, `{}`", r.rel),
                None => format!("`{}`", r.rel),
            };
            let warning = format!(
                "{at} would still be replaced: this pattern leaves out the {what} but not the \
                 {by} that takes its place. Choose one that matches both."
            );
            ui.add(Label::new(ticks(&warning, pal.removed)).wrap());
        }
    }
    let warned = hits.iter().any(|h| !h.effect.still_replaced.is_empty());
    match hits.iter().map(|h| file_count(&h.effect.preview)).sum() {
        // The warning above says why; the hint below would mislead.
        0 if warned => {}
        0 => {
            let none = format!(
                "Nothing in {these} matches. Paths start inside each project folder, and \
                 capital letters count."
            );
            ui.add(Label::new(RichText::new(none).color(pal.muted())).wrap());
        }
        n => {
            let files = plural(n, "file", "files");
            let says = format!("Leaves out {files} of {these}:");
            ui.label(RichText::new(says).color(pal.ink));
            for (i, h) in hits.iter().enumerate() {
                if file_count(&h.effect.preview) == 0 {
                    continue;
                }
                if let Some(name) = &h.name {
                    ui.add_space(4.0);
                    ui.label(RichText::new(name).strong().color(pal.ink));
                }
                // Every project's lists have the same titles.
                ui.push_id(i, |ui| {
                    let what = Lists::Matches(h.name.as_deref());
                    preview_view::lists(ui, &h.effect.preview, &h.lines, what)
                });
            }
        }
    }
}
