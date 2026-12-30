//! Backup and restore from the command line, with the app's own program:
//! what it prints, the code it ends with, and what it does while a copy of
//! the app has the data home. That copy is this test, as a real one would
//! put a window on the screen.

use project_transfer::model::{Folder, Os, Project};
use project_transfer::single_copy::{self, Claim, Guard};
use project_transfer::store::Store;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Output;

struct Computer {
    dir: tempfile::TempDir,
}

impl Computer {
    fn new() -> Computer {
        Computer {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }

    /// Where the program is started, outside the data home.
    fn here(&self) -> PathBuf {
        let here = self.dir.path().join("here");
        std::fs::create_dir_all(&here).unwrap();
        here
    }

    fn store(&self) -> Store {
        let store = Store::open_at(self.home()).unwrap();
        store.load_or_create_instance().unwrap();
        store
    }

    /// A project named `name` with a command for each of `commands`.
    fn set_up(&self, name: &str, commands: &[&str]) {
        let folder = Folder {
            id: uuid::Uuid::new_v4(),
            name: name.into(),
            local_path: Some(self.dir.path().join(name)),
        };
        let command = |label: &&str| {
            json!({
                "id": uuid::Uuid::new_v4(), "label": label, "line": "echo hello",
                "created_on": Os::current(), "updated_at_ms": 1, "deleted": false,
            })
        };
        let commands: Vec<Value> = commands.iter().map(command).collect();
        let project = Project {
            id: uuid::Uuid::new_v4(),
            name: name.into(),
            primary: folder.id,
            folders: vec![folder],
            commands: serde_json::from_value(commands.into()).unwrap(),
            last_transfer: None,
            description: Default::default(),
        };
        self.store().save_projects(&[project]).unwrap();
    }

    fn projects(&self) -> Vec<String> {
        let all = self.store().load_projects().unwrap();
        all.into_iter().map(|p| p.name).collect()
    }

    fn run(&self, args: &[&str]) -> Output {
        std::process::Command::new(env!("CARGO_BIN_EXE_project-transfer"))
            .args(args)
            .current_dir(self.here())
            .env("PROJECT_TRANSFER_HOME", self.home())
            .output()
            .unwrap()
    }

    /// What it printed, once it went well.
    fn said(&self, args: &[&str]) -> String {
        let out = self.run(args);
        let (said, why) = (text(&out.stdout), text(&out.stderr));
        assert!(out.status.success(), "{args:?}: {said}{why}");
        assert_eq!(why, "", "nothing but its answer");
        said
    }

    fn refused(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert_eq!(text(&out.stdout), "");
        text(&out.stderr)
    }

    fn open(&self) -> Guard {
        match single_copy::claim(&self.home()).unwrap() {
            Claim::Only(guard) => guard,
            Claim::Taken => panic!("the data home is taken"),
        }
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

fn backups(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    all.sort();
    all
}

#[test]
fn a_backup_without_a_name_goes_here_and_comes_back_whole() {
    let c = Computer::new();
    c.set_up("garden", &["Build", "Test"]);
    let said = c.said(&["backup"]);
    let files = backups(&c.here());
    let [file] = &files[..] else {
        panic!("{files:?}")
    };
    let name = file.file_name().unwrap().to_str().unwrap();
    assert!(name.starts_with("project-transfer-20") && name.ends_with(".json"));
    let start = "Saved 1 project, 2 commands and the settings to ";
    assert!(said.starts_with(start) && said.contains(name), "{said}");
    // The next one the same day takes no place of the first.
    c.said(&["backup"]);
    assert_eq!(backups(&c.here()).len(), 2);

    c.set_up("other", &[]);
    let said = c.said(&["restore", name]);
    let start = format!("Restored 1 project, 2 commands and the settings from {name}.\n");
    assert!(said.starts_with(&start), "{said}");
    assert_eq!(c.projects(), ["garden"]);
    // It names the way back, and that leads back.
    let undo = said.lines().nth(1).unwrap();
    let undo = undo.strip_prefix("To undo this, restore ").unwrap();
    c.said(&["restore", undo.strip_suffix('.').unwrap()]);
    assert_eq!(c.projects(), ["other"]);
}

#[test]
fn a_backup_takes_a_name_or_a_folder_and_replaces_nothing() {
    let c = Computer::new();
    c.set_up("garden", &["Build"]);
    let said = c.said(&["backup", "my projects.json", "--skip-settings"]);
    let start = "Saved 1 project and 1 command to ";
    assert!(said.starts_with(start), "{said}");
    let refused = c.refused(&["backup", "my projects.json"]);
    assert!(
        refused.contains("is there already. Choose another name"),
        "{refused}"
    );
    let refused = c.refused(&["backup", "nowhere/garden.json"]);
    assert!(refused.contains("There is no folder "), "{refused}");
    let folder = c.here().join("backups");
    std::fs::create_dir(&folder).unwrap();
    c.said(&["backup", "backups"]);
    assert_eq!(backups(&folder).len(), 1);
}

#[test]
fn an_open_app_is_backed_up_and_closes_for_a_restore() {
    let c = Computer::new();
    c.set_up("garden", &["Build"]);
    let open = c.open();
    c.said(&["backup", "garden.json"]);
    assert!(!open.show_asked(), "its window stays where it is");
    c.set_up("other", &[]);
    let request = c.home().join("close-to-restore");
    let said = std::thread::scope(|scope| {
        scope.spawn(|| {
            while std::fs::remove_file(&request).is_err() {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            drop(open);
        });
        c.said(&["restore", "garden.json"])
    });
    assert!(
        said.contains("has closed for this. Open it again."),
        "{said}"
    );
    assert_eq!(c.projects(), ["garden"]);
}

#[test]
fn an_app_that_is_at_work_stays_open_and_nothing_is_restored() {
    let c = Computer::new();
    c.set_up("garden", &["Build"]);
    c.said(&["backup", "garden.json"]);
    c.set_up("other", &[]);
    let _open = c.open();
    let refused = c.refused(&["restore", "garden.json"]);
    assert!(
        refused.contains("Project Transfer is open and at work"),
        "{refused}"
    );
    assert_eq!(c.projects(), ["other"]);
    assert!(!c.home().join("close-to-restore").exists());
}

#[test]
fn what_is_no_backup_changes_nothing() {
    let c = Computer::new();
    let refused = c.refused(&["backup"]);
    assert!(
        refused.starts_with("There is nothing to back up"),
        "{refused}"
    );
    assert!(!c.home().exists(), "a mistyped data folder is not made");
    c.set_up("garden", &[]);
    std::fs::write(c.here().join("notes.json"), "{}").unwrap();
    let refused = c.refused(&["restore", "notes.json"]);
    assert!(refused.contains("a Project Transfer backup"), "{refused}");
    assert!(c.refused(&["restore", "gone.json"]).contains("gone.json"));
    assert_eq!(c.projects(), ["garden"]);
}
