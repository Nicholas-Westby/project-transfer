use super::super::file_view::tests::{fetched, push, view};
use super::super::file_view::{Over, sheet};
use super::*;
use crate::viewer::Copies;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::sync::Arc;

/// This computer's copy shows as soon as it was read, and the other one
/// comes over the network a moment later: into the same opening, beside
/// lines that were laid out for one copy.
#[test]
fn a_copy_that_comes_later_shows_beside_the_one_here() {
    let long = "The beds get water every evening while it is dry, and the pots too. ".repeat(4);
    let hot = long.replacen("dry", "hot", 1);
    // Few lines have all the room there is, and many a bar beside them.
    for (wrap, more) in [(true, 0), (false, 0), (true, 200), (false, 200)] {
        let text = |line: &str| format!("# Beds\n{line}\n{}", "- weed\n".repeat(more));
        let (here, there) = (text(&long), text(&hot));
        let mut alone = Shown::build(fetched(here.as_bytes()), None);
        alone.waiting = true;
        let both = Shown::build(fetched(here.as_bytes()), fetched(there.as_bytes()));
        let mut h = Harness::builder()
            .with_context_setup(crate::ui::theme::install)
            .with_size(egui::vec2(1200.0, 800.0))
            .build_ui_state(
                move |ui, v: &mut FileView| {
                    sheet(ui, v, &Over { wrap, ..push() });
                },
                view(Copies::Both, Some(alone)),
            );
        let said = format!("wrap {wrap}, {more} lines more");
        h.get_by_label("Reading the copy on Desk…");
        assert_eq!(h.get_all_by_label("Line 1: # Beds").count(), 1, "{said}");
        h.state_mut().shown = Some(Arc::new(both));
        h.run_steps(4);
        assert_eq!(h.get_all_by_label("Line 1: # Beds").count(), 2, "{said}");
        let changed = h.get_all_by_label_contains("Line 2, changed: The beds get water");
        assert_eq!(changed.count(), 2, "{said}");
    }
}
