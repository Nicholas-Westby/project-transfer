//! Commands in groups, and the Organize sheet that arranges them, also
//! once a program changed the order under it.

use super::commands::with_shared_commands;
use super::{FakeBackend, shot, shot_at};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::model::groups::{Group, Row};
use project_transfer::model::{TextSize, ThemeChoice};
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
                rows: vec![],
            });
        });
    }
}

pub fn all(dir: &Path) {
    shot_at(dir, "16-organized", grouped(), [1100., 960.], |_| {});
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
