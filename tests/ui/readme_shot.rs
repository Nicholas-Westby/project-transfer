//! Renders the README screenshot from the seeded fake state, never a real
//! install. `cargo xtask screenshot` runs it and turns the PNG into webp.

use crate::ui_support::seed::now_ms;
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build};
use project_transfer::core::{Checked, OutputLine, RunStatus};
use project_transfer::transfer::check::{Found, Newer};
use project_transfer::ui::window::draw_buttons;

#[test]
#[ignore = "run by `cargo xtask screenshot`"]
fn readme_screenshot() {
    let path = std::env::var("README_SHOT_PNG").expect("set README_SHOT_PNG to the output path");
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        // A finished run has no spinner, so reruns draw the same pixels.
        for run in s.command_runs.values_mut() {
            run.status = RunStatus::Exited(Some(0));
            run.lines.retain(|l| !l.stderr);
            run.lines.push(OutputLine::new(false, "Done."));
        }
        // Both projects starred: the one shown has changes waiting on the
        // other computer, which its row in the list marks too.
        let (garden, tides) = (s.projects[0].id, s.projects[1].id);
        s.me.watch.starred = vec![garden, tides];
        let checked = |found| Checked {
            list: Default::default(),
            at_ms: now_ms() - 3 * 60_000,
            found: Ok(found),
        };
        let three_there = Found::Newer(Newer {
            here: 0,
            there: 3,
            description: None,
        });
        s.changes.checked.insert(garden, checked(three_there));
        s.changes.checked.insert(tides, checked(Found::Same));
        // Checked 3 minutes ago, every 15.
        s.changes.next_ms = Some(now_ms() + 12 * 60_000);
        // The other computer runs two commands for this one, which the
        // top bar says.
        crate::ui_support::remote::offered(s, "./scripts/token.sh");
        crate::ui_support::remote::history(s);
    });
    // Leave room for the search field, history and a complete output panel.
    let mut h = build(fake, Box::new(NoPicker), [SIZE[0], 1100.], 1.0, true);
    draw_buttons(&h.ctx);
    h.run_ok();
    let img = h.render().expect("render the window");
    img.save(&path).expect("save the png");
}
