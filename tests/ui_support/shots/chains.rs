use super::{FakeBackend, shot};
use egui_kittest::kittest::Queryable;
use project_transfer::chain::{Chain, Group, Step, When};
use std::path::Path;

pub fn all(dir: &Path) {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let p = &mut s.projects[0];
        let mut chain = p.commands[0].clone();
        chain.id = uuid::Uuid::from_u128(900);
        chain.label = "Prepare workspace".into();
        chain.line.clear();
        chain.last_run_hash = None;
        let step = |n: usize, when| Step {
            command: p.commands[n].id,
            when,
        };
        chain.chain = Some(Chain {
            groups: vec![
                Group {
                    name: "Set up".into(),
                    when: When::Always,
                    steps: vec![step(0, When::Always), step(1, When::Success)],
                },
                Group {
                    name: "Retry dependencies".into(),
                    when: When::Failure,
                    steps: vec![step(1, When::Always)],
                },
            ],
        });
        p.commands.insert(0, chain);
    });
    shot(dir, "51-chain-editor", fake.clone(), |h| {
        h.get_by_label("Edit Prepare workspace").click_accesskit()
    });
    shot(dir, "51-chain-review", fake.clone(), |h| {
        h.get_by_label("Run Prepare workspace").click_accesskit()
    });
    shot(dir, "51-chain-add", FakeBackend::seeded(), |h| {
        h.get_by_label("Add command").click_accesskit();
        h.run_ok();
        h.get_by_label("Chain").click_accesskit();
    });
}
