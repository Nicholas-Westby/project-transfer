use super::{FakeBackend, fixed_address, shot};
use egui_kittest::kittest::Queryable;
use project_transfer::ignore_rules::{Conditional, ProjectIgnores};
use std::path::Path;

pub fn all(dir: &Path) {
    for (id, history, clear) in [
        ("13f-advanced", false, false),
        ("13g-recovery", true, false),
        ("13h-clear-recovery", true, true),
    ] {
        shot(dir, id, crate::ui_support::recovery::seeded(), |h| {
            for button in ["Settings", "Advanced"] {
                h.get_by_label(button).click_accesskit();
                h.run_ok();
            }
            if history {
                h.get_by_label("Recovery history…").click_accesskit();
                h.run_ok();
            }
            if clear {
                h.get_by_label("Clear recovery history…").click_accesskit();
            }
        });
    }
    let f = FakeBackend::seeded();
    f.update(|s| {
        use project_transfer::ignore_rules::explain::Evidence;
        use project_transfer::manifest::Manifest;
        s.me.removed_default_ignores.push("bin/".into());
        s.me.conditional_ignores = vec![Conditional::new("bin/", "*.csproj")];
        let mut preview = crate::ui_support::sample_preview(s);
        let ignored = &mut preview.folders[0].ignored;
        let peer = Manifest {
            conditions: Some([("src".into(), vec![0])].into()),
            markers: [("src".into(), [(0, "Planner.csproj".into())].into())].into(),
            ..Default::default()
        };
        ignored.dirs = vec!["src/bin".into()].into();
        ignored.evidence = Evidence::pair(&peer, &Manifest::default(), false).into();
        s.transfer = project_transfer::core::TransferState::Ready(preview);
    });
    shot(dir, "13i-explain", f, |h| {
        h.get_by_label("Explain a path…").click_accesskit();
        h.run_ok();
        h.get_by_label("Relative path").focus();
        h.get_by_label("Relative path")
            .type_text("src/bin/debug/app.dll");
        h.run_ok();
        h.get_by_label("Check path").click_accesskit();
    });
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.me.conditional_ignores = vec![
            Conditional::new("bin/", "*.csproj"),
            Conditional::new("*.map", "package.json"),
        ];
    });
    super::shot_at(
        dir,
        "13c-conditional-defaults",
        fake,
        [1100.0, 1040.0],
        |h| {
            h.get_by_label("Settings").click_accesskit();
            h.run_ok();
            fixed_address(h);
            h.get_by_label("Ignore list").click_accesskit();
            h.run_ok();
        },
    );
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
