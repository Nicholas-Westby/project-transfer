//! A run moves nothing in a list of commands, also the first one since the
//! app opened, which brings its row the words that tell of it and History:
//! their room was there before.

use super::chains::click;
use super::compact::{H, window};
use crate::ui_support::FakeBackend;
use crate::ui_support::a11y::{dialogs, name, nodes};
use crate::ui_support::compact::crowded;
use crate::ui_support::remote::{DESKTOP, TOKEN};
use egui::accesskit::Role;
use egui::{Rect, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{CommandRun, History, PastRun, RunStatus, UiState};
use project_transfer::model::groups::Row;
use project_transfer::model::{CommandView, TextSize};
use project_transfer::remote_commands::{environment, offered};
use std::sync::Arc;
use uuid::Uuid;

/// Nothing ran yet.
fn none_ran(s: &mut UiState) {
    s.command_runs.clear();
    s.remote_runs.clear();
    s.history = History::default();
}

/// Each of the commands ran once for a computer, and stands so.
fn all_ran(s: &mut UiState, status: &RunStatus) {
    let project = s.projects[0].id;
    let mut run = CommandRun::started(Some("Laptop Quiet Finch".into()));
    run.status = status.clone();
    let mut past = |project, row| {
        let source = "Requested by Laptop Quiet Finch".into();
        s.history.start(PastRun::new(project, row, source));
    };
    for c in &s.projects[0].commands {
        past(project, Row::Here(c.id));
        s.command_runs.insert(c.id, run.clone());
    }
    for c in &s.remote_commands[&DESKTOP] {
        past(c.project, Row::There(DESKTOP, c.id));
        let at = (DESKTOP, c.project, c.id);
        s.remote_runs.insert(at, run.clone());
    }
    assert!(s.remote_runs.keys().any(|k| k.2 == TOKEN));
}

/// `crowded` before anything ran, in a wide window.
fn list(set: fn(&mut UiState)) -> (Arc<FakeBackend>, H) {
    let (fake, mut h) = window(|s| {
        crowded(s);
        // One with all there is to do with a command.
        let last = s.projects[0].commands.last_mut();
        last.expect("Café crème and names").linked_to = Some(Uuid::from_u128(9));
        // What the app does itself runs in its row too, here and there.
        let own = environment(&[DESKTOP], 5);
        let mut theirs = s.projects[0].clone();
        theirs.commands = vec![environment(&[s.me.id], 6)];
        s.projects[0].commands.push(own);
        let offers = s.remote_commands.get_mut(&DESKTOP).unwrap();
        offers.extend(offered(&[theirs], s.me.id));
        none_ran(s);
        set(s);
    });
    h.set_size(vec2(2000.0, 2600.0));
    h.run_ok();
    (fake, h)
}

/// Where each control of the list is, or of the sheet with one open, but
/// for those that a run brings.
fn places(h: &H) -> Vec<(String, Rect)> {
    let sheet = dialogs(h).pop();
    let within = |n: &egui_kittest::Node<'_>| match &sheet {
        Some(d) => n.accesskit_node().is_descendant_of(&d.accesskit_node()),
        None => true,
    };
    let of_run = |n: &str| {
        let whose = ["Stop ", "History of "].iter().any(|w| n.starts_with(w));
        whose || n.contains(" Output of ") || n.ends_with("all command output")
    };
    let all = nodes(h).into_iter().filter(within);
    all.filter(|n| n.accesskit_node().role() == Role::Button)
        .map(|n| (name(&n), n.rect()))
        .filter(|(n, _)| !of_run(n))
        .collect()
}

/// Runs all of the commands for the first time in windows of all `widths`,
/// where `open` made the list ready.
fn stays(set: fn(&mut UiState), open: fn(&mut H), widths: impl Iterator<Item = usize>) {
    let (fake, mut h) = list(set);
    open(&mut h);
    let mut moved = Vec::new();
    for wide in widths {
        h.set_size(vec2(wide as f32, 2600.0));
        for status in [RunStatus::Running, RunStatus::Exited(Some(3))] {
            fake.update(none_ran);
            h.run_ok();
            let was = places(&h);
            fake.update(|s| all_ran(s, &status));
            h.run_ok();
            let is = places(&h);
            assert_eq!(was.len(), is.len(), "{was:?} {is:?}");
            let moves = was.iter().zip(&is).find(|((n, a), (m, b))| {
                // Headings and names say what runs, and how it went.
                assert!(m.starts_with(n.as_str()), "{n:?}, {m:?}");
                (a.min - b.min).length() > 0.6
            });
            moved.extend(moves.map(|(a, b)| format!("{status:?} at {wide}: {a:?}, {b:?}")));
        }
    }
    assert!(moved.is_empty(), "{}", moved.join("\n"));
}

#[test]
fn the_first_run_moves_nothing_in_a_window_of_any_width() {
    stays(|_| (), |_| (), (450..=1300).step_by(10));
}

/// There it also brings what shows and hides the outputs.
#[test]
fn nor_in_a_project_without_groups() {
    let none = |s: &mut UiState| s.me.command_order.clear();
    stays(none, |_| (), (450..=1300).step_by(10));
}

#[test]
fn nor_does_it_with_larger_text() {
    let larger = |s: &mut UiState| s.me.text_size = TextSize(150);
    stays(larger, |_| (), (675..=1950).step_by(25));
}

#[test]
fn nor_in_the_list_of_a_computers_commands() {
    let open = |h: &mut H| click(h, "3 remote commands");
    stays(|_| (), open, (300..=1300).step_by(10));
}

#[test]
fn nor_in_the_compact_view_with_rows_open() {
    let compact = |s: &mut UiState| s.me.command_view = CommandView::Compact;
    let open = |h: &mut H| {
        let names = ["Install git hooks", "Fetch dependencies", "API token"];
        let all = places(h).into_iter().map(|(n, _)| n);
        let rows = all.filter(|n| names.iter().any(|m| n.starts_with(m)));
        let rows: Vec<String> = rows.collect();
        assert_eq!(rows.len(), names.len(), "{rows:?}");
        for n in rows {
            h.get_by_role_and_label(Role::Button, &n).click_accesskit();
            h.run_ok();
        }
    };
    stays(compact, open, (450..=1300).step_by(10));
}

/// Nothing is kept from the script while there is nothing to tell.
#[test]
fn a_script_has_the_room_of_a_run_until_there_is_one() {
    let (fake, mut h) = list(|_| ());
    h.set_size(vec2(1000.0, 2600.0));
    h.run_ok();
    let at = |h: &H, part: &str| {
        let all = nodes(h).into_iter().find(|n| name(n).contains(part));
        all.expect("it is in the list").rect()
    };
    let (script, edit) = ("names.txt", "Edit Café crème and names");
    let (whole, last) = (at(&h, script), at(&h, edit));
    fake.update(|s| all_ran(s, &RunStatus::Exited(Some(0))));
    h.run_ok();
    let words = at(&h, "Output of Café crème and names");
    assert!(whole.right() > words.left() + 50.0, "{whole:?} {words:?}");
    assert!(whole.right() < last.left() - 8.0, "{whole:?} {last:?}");
    let (cut, still) = (at(&h, script), at(&h, edit));
    assert_eq!((whole.min, last), (cut.min, still));
    assert!(cut.right() < words.left() - 8.0, "{cut:?} {words:?}");
}
