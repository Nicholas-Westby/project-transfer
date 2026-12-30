//! Commands in groups, and the Organize sheet that arranges them, also
//! once a program changed the order under it.

use super::commands::with_shared_commands;
use super::{FakeBackend, shot, shot_at};
use crate::ui_support::remote::DEPS;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{CommandRun, UiState};
use project_transfer::model::groups::{Fold, Group, Row};
use project_transfer::model::{CommandView, TextSize, ThemeChoice};
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;

type Window = Harness<'static, App>;

fn grouped() -> Arc<FakeBackend> {
    let f = with_shared_commands();
    f.update(|s| {
        let p = &s.projects[0];
        let order = s.me.command_order.entry(p.id).or_default();
        order.groups = ["Frequent commands", "Bot commands"]
            .into_iter()
            .enumerate()
            .map(|(n, name)| Group {
                name: name.into(),
                color: n,
                rows: vec![Row::Here(p.commands[n].id)],
                ..Group::default()
            })
            .collect();
    });
    f
}

fn open(h: &mut Window) {
    h.get_by_label("Organize").click_accesskit();
    h.run_ok();
}

/// Edits the order, and then a program adds a group.
fn changed(f: Arc<FakeBackend>) -> impl FnOnce(&mut Window) {
    move |h| {
        open(h);
        h.get_by_label("Move group 2 up").click_accesskit();
        h.run_ok();
        f.update(|s| {
            let order = s.me.command_order.values_mut().next();
            order.expect("the groups").groups.push(Group {
                name: "Release".into(),
                color: 2,
                ..Group::default()
            });
        });
    }
}

/// Groups in groups, with a run that Laptop Quiet Finch asked for in one.
fn nested(folded: Option<Fold>, change: impl FnOnce(&mut UiState)) -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(|s| {
        super::super::nested::nested(s);
        let run = CommandRun::started(Some("Laptop Quiet Finch".into()));
        s.command_runs.insert(DEPS, run);
        let order = s.me.command_order.values_mut().next();
        if let Some(fold) = folded {
            order.expect("the groups").fold(&fold, true);
        }
        change(s);
    });
    f
}

fn groups_in_groups(dir: &Path) {
    let all = |s: &mut UiState| {
        s.command_runs
            .values_mut()
            .for_each(|r| r.lines.truncate(2))
    };
    shot_at(dir, "16u-nested", nested(None, all), [1100., 1100.], |_| {});
    let release = Fold::Group("Build > Release".into());
    shot_at(
        dir,
        "16v-nested-folded-compact-light",
        nested(Some(release), |s| {
            s.me.command_view = CommandView::Compact;
            s.me.theme = ThemeChoice::Light;
        }),
        [1100., 960.],
        |_| {},
    );
    let f = nested(Some(Fold::All), |s| s.me.text_size = TextSize(150));
    shot_at(dir, "16w-nested-all-folded-150", f, [900., 700.], |h| {
        h.get_by_label("Expand groups").scroll_to_me();
        h.run_ok();
    });
    shot_at(
        dir,
        "16x-nested-organize",
        nested(None, |_| ()),
        [1100., 960.],
        open,
    );
    let f = nested(None, |s| s.me.text_size = TextSize(150));
    shot_at(dir, "16y-nested-organize-150", f, [900., 700.], |h| {
        open(h);
        h.get_by_label("Move to… for group 1.1").click_accesskit();
        h.run_ok();
    });
}

pub fn all(dir: &Path) {
    shot_at(dir, "16-organized", grouped(), [1100., 960.], |_| {});
    groups_in_groups(dir);
    shot(dir, "16-organize", grouped(), open);
    let f = grouped();
    shot(dir, "16s-organize-changed", f.clone(), changed(f));
    let f = grouped();
    f.update(|s| {
        s.me.theme = ThemeChoice::Light;
        s.me.text_size = TextSize(150);
    });
    let name = "16t-organize-changed-light-150";
    shot_at(dir, name, f.clone(), [900., 700.], changed(f));
}
