use super::*;
use crate::command_text::CommandText;
use crate::model::{Command, CommandView, ListWidth, Os, ProjectSort};

#[test]
fn create_project_makes_the_first_folder_primary_and_saves() {
    let f = Fixture::new();
    let p = f.create("  Garden  ", "app");
    assert_eq!(p.name, "Garden");
    assert_eq!(p.folders.len(), 1);
    assert_eq!(p.folders[0].name, "app");
    assert_eq!(
        p.folders[0].local_path.as_deref(),
        Some(f.folder("app").as_path())
    );
    assert_eq!(p.primary, p.folders[0].id);
    assert_eq!(f.store().load_projects().unwrap(), vec![p]);
    assert_eq!(f.last_activity().kind, ActivityKind::Info);
}

#[test]
fn create_project_refuses_a_blank_name_or_missing_folder() {
    let f = Fixture::new();
    f.act(Action::CreateProject {
        name: " ".into(),
        folder: f.folder("app"),
    });
    assert_eq!(f.last_activity().text, "Enter a name for the project.");
    f.act(Action::CreateProject {
        name: "X".into(),
        folder: f.dir.path().join("nope"),
    });
    assert_eq!(f.last_activity().kind, ActivityKind::Error);
    assert!(f.core.state().projects.is_empty());
}

#[test]
fn add_folder_keeps_the_primary_and_suffixes_a_clashing_name() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let other = f.dir.path().join("elsewhere/app");
    std::fs::create_dir_all(&other).unwrap();
    f.act(Action::AddFolder(p.id, f.folder("docs")));
    f.act(Action::AddFolder(p.id, other));
    let q = f.project();
    let names: Vec<_> = q.folders.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(names, ["app", "docs", "app 2"]);
    assert_eq!(q.primary, p.primary);
    assert_eq!(f.store().load_projects().unwrap()[0], q);
}

#[test]
fn a_folder_inside_another_projects_folder_is_refused() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let inner = f.folder("app/sub");
    f.act(Action::AddFolder(p.id, inner));
    assert_eq!(f.project().folders.len(), 1);
    let line = f.last_activity();
    assert_eq!(line.kind, ActivityKind::Error);
    assert!(line.text.contains("overlaps"), "{}", line.text);
}

#[test]
fn removing_the_primary_moves_it_to_the_next_folder() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    f.act(Action::AddFolder(p.id, f.folder("docs")));
    f.act(Action::AddFolder(p.id, f.folder("tools")));
    let docs = f.project().folders[1].id;
    f.act(Action::RemoveFolder(p.id, p.primary));
    let q = f.project();
    assert_eq!(q.folders.len(), 2);
    assert_eq!(q.primary, docs);
    assert!(f.folder("app").is_dir(), "files stay on disk");
    // The last folder in the list hands primary back to the one before it.
    let tools = q.folders[1].id;
    f.act(Action::SetPrimary(p.id, tools));
    f.act(Action::RemoveFolder(p.id, tools));
    assert_eq!(f.project().primary, docs);
    assert_eq!(f.store().load_projects().unwrap()[0].primary, docs);
}

#[test]
fn the_last_folder_cannot_be_removed() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    f.act(Action::RemoveFolder(p.id, p.primary));
    assert_eq!(f.project(), p);
    let line = f.last_activity();
    assert_eq!(line.kind, ActivityKind::Error);
    assert!(line.text.contains("at least one folder"), "{}", line.text);
}

#[test]
fn set_primary_only_accepts_a_folder_of_the_project() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    f.act(Action::SetPrimary(p.id, uuid::Uuid::new_v4()));
    assert_eq!(f.project().primary, p.primary);
    assert_eq!(f.last_activity().kind, ActivityKind::Error);
}

#[test]
fn delete_project_forgets_it_but_keeps_the_files() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    std::fs::write(f.folder("app").join("keep.txt"), "x").unwrap();
    let kept = crate::model::Baselines {
        folders: [(p.folders[0].id, vec![7])].into(),
        ..crate::model::Baselines::none(uuid::Uuid::new_v4())
    };
    f.store().save_baselines(p.id, &kept).unwrap();
    f.act(Action::DeleteProject(p.id));
    assert!(f.core.state().projects.is_empty());
    assert!(f.store().load_projects().unwrap().is_empty());
    assert_eq!(f.store().load_baselines(p.id, kept.peer).unwrap(), None);
    assert_eq!(
        std::fs::read_to_string(f.folder("app").join("keep.txt")).unwrap(),
        "x"
    );
}

#[test]
fn the_list_sort_is_kept_and_a_dragged_order_makes_it_manual() {
    let f = Fixture::new();
    let saved = || f.store().load_or_create_instance().unwrap();
    f.act(Action::SetProjectSort(ProjectSort::Name));
    assert_eq!(saved().project_sort, ProjectSort::Name);
    let order = vec![uuid::Uuid::from_u128(2), uuid::Uuid::from_u128(1)];
    f.act(Action::SetProjectOrder(order.clone()));
    let s = saved();
    assert_eq!(
        (s.project_sort, s.project_order),
        (ProjectSort::Manual, order)
    );
    assert_eq!(f.core.state().me, saved());
}

#[test]
fn the_list_width_is_kept() {
    let f = Fixture::new();
    let saved = || f.store().load_or_create_instance().unwrap();
    f.act(Action::SetListWidth(ListWidth::Resizable(312.0)));
    assert_eq!(saved().list_width, ListWidth::Resizable(312.0));
    f.act(Action::SetListWidth(ListWidth::FitContent));
    assert_eq!(saved().list_width, ListWidth::FitContent);
    assert_eq!(f.core.state().me, saved());
}

#[test]
fn the_view_of_the_commands_is_kept() {
    let f = Fixture::new();
    let saved = || f.store().load_or_create_instance().unwrap();
    for view in [CommandView::Compact, CommandView::Full] {
        f.act(Action::SetCommandView(view));
        assert_eq!(saved().command_view, view);
        assert_eq!(f.core.state().me, saved());
    }
}

#[test]
fn hiding_the_tours_is_kept_and_so_is_bringing_them_back() {
    let f = Fixture::new();
    let saved = || f.store().load_or_create_instance().unwrap();
    for on in [false, true] {
        f.act(Action::SetTours(on));
        assert_eq!(saved().hide_tours, !on);
        assert_eq!(f.core.state().me, saved());
    }
}

#[test]
fn rename_and_folder_path_changes_persist() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    f.act(Action::RenameProject(p.id, "Web".into()));
    let moved = f.folder("moved");
    f.act(Action::SetFolderPath(p.id, p.primary, moved.clone()));
    let q = f.store().load_projects().unwrap().remove(0);
    assert_eq!(q.name, "Web");
    assert_eq!(q.folders[0].local_path, Some(moved));
}

fn live(p: &crate::model::Project) -> Vec<Command> {
    p.commands.iter().filter(|c| !c.deleted).cloned().collect()
}

#[test]
fn commands_are_added_edited_and_deleted_with_fresh_times() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let before = crate::transfer::projects::now_ms();
    f.act(Action::AddCommand(
        p.id,
        CommandText::new("Build", "cargo build"),
    ));
    let c = f.project().commands[0].clone();
    assert_eq!(
        (c.label.as_str(), c.line.as_str()),
        ("Build", "cargo build")
    );
    assert_eq!(c.created_on, Os::current());
    assert!(c.updated_at_ms >= before && !c.deleted && c.last_run_hash.is_none());

    std::thread::sleep(Duration::from_millis(5));
    f.act(Action::EditCommand(
        p.id,
        c.id,
        CommandText::new("Test", "cargo test"),
    ));
    let e = f.project().commands[0].clone();
    assert_eq!((e.label.as_str(), e.line.as_str()), ("Test", "cargo test"));
    assert!(e.updated_at_ms > c.updated_at_ms);

    std::thread::sleep(Duration::from_millis(5));
    f.act(Action::DeleteCommand(p.id, c.id));
    let d = f.project().commands[0].clone();
    assert!(d.deleted, "a deleted marker stays so the deletion spreads");
    assert!(d.updated_at_ms > e.updated_at_ms);
    assert!(live(&f.project()).is_empty());
    assert_eq!(f.store().load_projects().unwrap()[0].commands[0], d);
}

#[test]
fn project_names_are_free_but_folder_names_are_checked() {
    let f = Fixture::new();
    let p = f.create("What Next?", "app");
    assert_eq!(p.name, "What Next?");
    f.act(Action::RenameProject(p.id, "a/b: CON".into()));
    assert_eq!(f.project().name, "a/b: CON");

    // A folder's name travels too, so one Windows can't hold is refused.
    // Windows can't make that folder at all, so there it gets a name no
    // system takes.
    let bad = if cfg!(windows) { " notes" } else { "notes:old" };
    f.act(Action::AddFolder(p.id, f.folder(bad)));
    assert_eq!(f.project().folders.len(), 1);
    let line = f.last_activity().text;
    assert!(
        line.contains(&format!("Folder name `{bad}`")) && line.contains("Rename the folder"),
        "{line}"
    );
}

#[test]
fn the_home_folder_and_disk_roots_are_not_project_folders() {
    let f = Fixture::new();
    let home = directories::BaseDirs::new()
        .unwrap()
        .home_dir()
        .to_path_buf();
    let root = home.ancestors().last().unwrap().to_path_buf();
    for (path, says) in [(home, "home folder"), (root, "top of a disk")] {
        f.act(Action::CreateProject {
            name: "Everything".into(),
            folder: path.clone(),
        });
        let line = f.last_activity();
        assert_eq!(line.kind, ActivityKind::Error, "{path:?}");
        assert!(line.text.contains(says), "{}", line.text);
    }
    assert!(f.core.state().projects.is_empty());
}

#[test]
fn a_folder_name_with_a_trailing_space_is_refused() {
    let f = Fixture::new();
    let path = f.folder("app ");
    f.act(Action::CreateProject {
        name: "Garden".into(),
        folder: path,
    });
    let line = f.last_activity();
    assert_eq!(line.kind, ActivityKind::Error);
    assert!(line.text.contains("Windows"), "{}", line.text);
    assert!(f.core.state().projects.is_empty());
}

#[test]
fn a_description_is_saved_without_trailing_blank_lines() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    f.act(Action::SetDescription(
        p.id,
        "Plans the beds.\nWaters on Mondays.\n\n".into(),
    ));
    let d = f.project().description;
    assert_eq!(d.text, "Plans the beds.\nWaters on Mondays.");
    assert!(d.at_ms > 0);
    assert_eq!(f.store().load_projects().unwrap()[0].description, d);
}

#[test]
fn locally_chosen_paths_can_be_reused_across_projects_only() {
    let f = Fixture::new();
    let first = f.create("Garden", "app");
    f.act(Action::AddFolder(first.id, f.folder("docs")));
    f.act(Action::CreateProject {
        name: "Garden".into(),
        folder: f.folder("app"),
    });
    let second = f.core.state().projects[1].clone();
    assert_ne!(first.id, second.id);
    assert_ne!(first.primary, second.primary);
    f.act(Action::AddFolder(second.id, f.folder("docs")));
    f.act(Action::AddFolder(second.id, f.folder("app")));
    assert_eq!(f.last_activity().kind, ActivityKind::Error);
    f.act(Action::SetFolderPath(
        second.id,
        second.primary,
        f.folder("other"),
    ));
    f.act(Action::SetFolderPath(
        second.id,
        second.primary,
        f.folder("app"),
    ));
    let saved = f.store().load_projects().unwrap();
    assert_eq!(saved[1].folders.len(), 2);
    for i in 0..2 {
        assert_eq!(
            saved[0].folders[i].local_path,
            saved[1].folders[i].local_path
        );
    }
    f.act(Action::DeleteProject(first.id));
    assert_eq!(f.project().id, second.id);
}
