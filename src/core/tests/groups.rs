//! The groups of the project list are kept with the settings: they last
//! over a restart and a backup, and a deleted project leaves its group.
use super::*;
use crate::backup::Operation;
use crate::command_text::CommandText;
use crate::model::ProjectId;
use crate::model::project_groups::{ARCHIVE, GroupEdit};
use uuid::Uuid;

const GROUP: Uuid = Uuid::from_u128(5);

fn archive(f: &Fixture, project: ProjectId) {
    f.act(Action::GroupProjects(GroupEdit::Create {
        id: GROUP,
        name: ARCHIVE.into(),
        into: None,
        projects: vec![project],
    }));
}

fn group_of(core: &AppCore, project: ProjectId) -> Option<Uuid> {
    core.state().me.project_groups.of(project)
}

#[test]
fn a_group_lasts_over_a_restart_and_a_backup() {
    let mut f = Fixture::new();
    let id = f.create("Garden", "garden").id;
    archive(&f, id);
    assert_eq!(group_of(&f.core, id), Some(GROUP));
    let path = f.dir.path().join("backup.json");
    f.act(Action::Backup(path.clone(), true));
    assert!(path.exists(), "{:?}", Operation::Backup);
    let home = f.dir.path().to_owned();
    // One copy runs per data home, so this one ends before the next starts.
    f.core = AppCore::start_with(store_in(&home.join("other")), None, opts(&home)).unwrap();
    let again = AppCore::start_with(f.store(), None, opts(&home)).unwrap();
    assert_eq!(group_of(&again, id), Some(GROUP));
    let kept = again.state().me.project_groups.clone();
    again.act(Action::GroupProjects(GroupEdit::Delete(GROUP)));
    again.settle();
    assert_eq!(group_of(&again, id), None);
    assert_eq!(again.state().projects.len(), 1, "only the group went");
    let text = std::fs::read_to_string(&path).unwrap();
    let saved: serde_json::Value = serde_json::from_str(&text).unwrap();
    let want = serde_json::to_value(&kept).unwrap();
    assert!(text.contains(&GROUP.to_string()), "{saved}: {want}");
}

#[test]
fn a_deleted_project_leaves_its_group() {
    let f = Fixture::new();
    let id = f.create("Garden", "garden").id;
    archive(&f, id);
    f.act(Action::DeleteProject(id));
    assert!(f.core.state().projects.is_empty());
    let groups = f.core.state().me.project_groups.clone();
    assert_eq!((groups.of(id), groups.groups.len()), (None, 1));
}

/// What its user adds goes to Ungrouped, and has to be there to see.
#[test]
fn a_command_that_is_added_opens_ungrouped_and_no_group() {
    use crate::model::groups::{CommandOrder, Fold, Group, Row};
    let f = Fixture::new();
    let id = f.create("Garden", "garden").id;
    let add = |label: &str| {
        f.act(Action::AddCommand(id, CommandText::new(label, "echo hi")));
    };
    add("Build");
    let order = CommandOrder {
        groups: vec![Group {
            name: "Everyday".into(),
            rows: vec![Row::Here(f.project().commands[0].id)],
            ..Default::default()
        }],
        ..Default::default()
    };
    f.act(Action::OrderCommands(id, order));
    f.act(Action::FoldCommands(id, Fold::All, true));
    let folds = || {
        let order = f.core.state().me.command_order[&id].clone();
        (order.groups[0].folded, order.loose_folded)
    };
    assert_eq!(folds(), (true, true));
    let first = f.project().commands[0].id;
    let text = CommandText::new("Build it", "echo hi");
    f.act(Action::EditCommand(id, first, text));
    assert_eq!(folds(), (true, true), "an edit adds no row");
    add("Test");
    assert_eq!(folds(), (true, false));
}
