//! Home where this computer has no projects of its own yet.

use crate::ui_support::{FakeBackend, home, ui_harness};
use egui_kittest::kittest::Queryable;
use uuid::Uuid;

/// Nothing here can be grouped, moved or compared.
#[test]
fn without_projects_home_says_so_and_names_what_the_other_computer_has() {
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.projects.clear();
        let one = s.remote_projects[&Uuid::from_u128(12)].clone();
        s.remote_projects.clear();
        for n in 1..=7 {
            let mut p = one.clone();
            p.name = format!("garden {n}");
            s.remote_projects.insert(Uuid::from_u128(100 + n), p);
        }
    });
    let mut h = ui_harness(f);
    home(&mut h);
    h.get_by_label("No projects here yet");
    h.get_by_label_contains("7 projects are only on Desktop Swift Heron: garden 1,");
    h.get_by_label_contains("garden 5 and 2 more. Pull in the list on the left");
    let gone = ["Choose projects to move…", "Manage groups…", "Check now"];
    for name in gone {
        assert!(h.query_by_label(name).is_none(), "{name}");
    }
}
