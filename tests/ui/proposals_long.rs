//! A long command in the proposal sheet. A command may be 16 KiB of short
//! lines, ten to a proposal, and drawing every line in every frame would
//! slow the sheet to a crawl: only the lines that show are drawn. A screen
//! reader still finds every line, and one it asks for scrolls into view.

use crate::ui_support::drawn::painted;
use crate::ui_support::proposals::{self, DEPLOY, new_text};
use crate::ui_support::{FakeBackend, ui_harness};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::proposals::What;
use project_transfer::ui::App;

type H = Harness<'static, App>;

const LINES: usize = 2_000;

/// `{word} 1` to `{word} 2000`, then `{word} done`.
fn steps(word: &str) -> String {
    let each = (1..=LINES).map(|n| format!("{word} {n}\n"));
    each.collect::<String>() + &format!("{word} done")
}

/// How many rows of a command's text the last frame drew: each paints
/// what goes before it, its number or its word and sign.
fn rows(h: &H) -> usize {
    let gutter = |t: &str| {
        t.parse::<usize>().is_ok() || t.starts_with("Removed -") || t.starts_with("Added   +")
    };
    painted(h).iter().filter(|(t, _)| gutter(t)).count()
}

/// The lines in sight in the last frame: only those are painted.
fn shown(h: &H) -> Vec<String> {
    let texts = painted(h).into_iter().map(|(t, _)| t);
    texts
        .filter(|t| t.starts_with("echo ") || t.starts_with("old "))
        .collect()
}

/// Only the rows that show are drawn, and `last`, far down, shows when a
/// screen reader asks for it.
fn only_what_shows(h: &mut H, first: &str, last: &str) {
    let (drawn, now) = (rows(h), shown(h));
    assert!(drawn > 0 && drawn < 200, "{drawn} rows drawn");
    assert!(now.iter().any(|t| t == first), "{now:?}");
    assert!(!now.iter().any(|t| t == "echo done"), "{now:?}");
    h.get_by_label(last).scroll_to_me();
    h.run_steps(2);
    let (drawn, now) = (rows(h), shown(h));
    assert!(drawn > 0 && drawn < 200, "{drawn} rows drawn");
    assert!(now.iter().any(|t| t == "echo done"), "{now:?}");
    assert!(!now.iter().any(|t| t == first), "{now:?}");
}

#[test]
fn a_long_new_command_draws_only_the_lines_that_show() {
    let fake = FakeBackend::seeded();
    fake.update(|s| new_text(s, &steps("echo")));
    let mut h = ui_harness(fake);
    // Every line is there for a screen reader, drawn or not.
    for n in [1, 2, 1_000, LINES] {
        h.get_by_label(&format!("Line {n}: echo {n}"));
    }
    only_what_shows(&mut h, "echo 1", &format!("Line {}: echo done", LINES + 1));
}

#[test]
fn a_long_change_draws_only_the_lines_that_show() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        proposals::change_one(s);
        let deploy = s.projects[0].commands.iter_mut().find(|c| c.id == DEPLOY);
        deploy.unwrap().line = steps("old");
        if let What::Change(c) = &mut s.proposals[0].items[0].what {
            c.line = Some(steps("echo"));
        }
    });
    let mut h = ui_harness(fake);
    for n in [1, 1_000, LINES] {
        h.get_by_label(&format!("Removed: old {n}"));
        h.get_by_label(&format!("Added: echo {n}"));
    }
    only_what_shows(&mut h, "old 1", "Added: echo done");
}
