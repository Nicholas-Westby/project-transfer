use super::*;

#[test]
fn line_counts_are_said_with_thousands_marked() {
    assert_eq!(lines_said(1), "1 line");
    assert_eq!(lines_said(2), "2 lines");
    assert_eq!(lines_said(14_999), "14,999 lines");
}

/// A change is compared once while it shows, not every frame.
#[test]
fn a_change_is_worked_out_once_while_it_shows() {
    let ctx = egui::Context::default();
    let before = "make\n".repeat(2000);
    let after = format!("{before}make test\n");
    let mut got: Vec<Lines> = Vec::new();
    for _ in 0..2 {
        let mut out = ctx.run_ui(Default::default(), |ui| {
            got.push(diffed(ui, &before, &after));
            got.push(folded(ui, &after, Reader::Shell));
        });
        out.textures_delta.clear();
    }
    assert!(Arc::ptr_eq(&got[0], &got[2]), "the change, again");
    assert!(Arc::ptr_eq(&got[1], &got[3]), "the text, again");
    let last = got[0].last().unwrap();
    assert_eq!((last.mark, last.text()), (Mark::Added, "make test".into()));
}
