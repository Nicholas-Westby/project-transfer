use super::{FakeBackend, fixed_address, shot};
use egui_kittest::kittest::Queryable;
use project_transfer::ignore_rules::{Conditional, ProjectIgnores};
use std::path::Path;

pub fn all(dir: &Path) {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.me.conditional_ignores = vec![
            Conditional::new("bin/", "*.csproj"),
            Conditional::new("*.map", "package.json"),
        ];
    });
    shot(dir, "13c-conditional-defaults", fake, |h| {
        h.get_by_label("Settings").click_accesskit();
        h.run_ok();
        fixed_address(h);
        h.get_by_label("bin/ alongside *.csproj").scroll_to_me();
    });
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.me.project_ignores.insert(
            s.projects[0].id,
            ProjectIgnores {
                patterns: vec!["exports/".into()],
                conditional: vec![Conditional::new("build/", "build.gradle")],
            },
        );
    });
    shot(dir, "13d-project-ignores", fake, |h| {
        h.get_by_label("Project ignores (2)").click_accesskit();
        h.run_ok();
        h.get_by_label("Rules from Settings").click_accesskit();
    });
    shot(dir, "13e-ignore-condition", FakeBackend::seeded(), |h| {
        h.get_by_label("Project ignores").click_accesskit();
        h.run_ok();
        h.get_by_label("New pattern").focus();
        h.get_by_label("New pattern").type_text("bin/");
        h.run_ok();
        h.get_by_label("Add condition").click_accesskit();
        h.run_ok();
        h.get_by_label("Only alongside, file name pattern").focus();
        h.get_by_label("Only alongside, file name pattern")
            .type_text("*.csproj");
    });
}
