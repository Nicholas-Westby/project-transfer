//! Inputs that take files, in a run sheet: the files are chosen with the
//! system's picker, listed with their sizes and what shows of them, and
//! taken off one at a time, and what is wrong with them is said before the
//! run is asked for.

use crate::ui_support::remote::{self, DESKTOP, TOKEN};
use crate::ui_support::run_files::until_read;
use crate::ui_support::typed::{click_last_button, open_run, typed, with_release};
use crate::ui_support::{FakeBackend, TEST_SIZE, build};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::model::Os;
use project_transfer::protocol::RunOf;
use project_transfer::ui::{App, Backend, FolderPicker, Sheet};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub(super) const LINE: &str = "./publish.sh \"$INPUT_NOTES\" \"$INPUT_SHOTS\"";

/// Hands out the files queued for it, one choice at a time, and keeps
/// what it was asked.
#[derive(Clone, Default)]
pub(super) struct Picker {
    queued: Arc<Mutex<VecDeque<Vec<PathBuf>>>>,
    asked: Arc<Mutex<Vec<(String, bool)>>>,
}

impl Picker {
    pub(super) fn queue(&self, files: &[&Path]) {
        let files = files.iter().map(|p| p.to_path_buf()).collect();
        self.queued.lock().unwrap().push_back(files);
    }
}

impl FolderPicker for Picker {
    fn pick_folder(&self, _title: &str) -> Option<PathBuf> {
        None
    }

    fn pick_files(&self, title: &str, many: bool) -> Vec<PathBuf> {
        self.asked.lock().unwrap().push((title.into(), many));
        self.queued.lock().unwrap().pop_front().unwrap_or_default()
    }
}

/// A pull request's notes and two screenshots, in `dir`.
pub(super) fn prepared(dir: &Path) -> [PathBuf; 3] {
    let [notes, a, b] = ["notes.md", "a.png", "b.png"].map(|n| dir.join(n));
    std::fs::write(&notes, "ready\n").unwrap();
    std::fs::write(&a, vec![0u8; 1500]).unwrap();
    std::fs::write(&b, vec![0u8; 20]).unwrap();
    [notes, a, b]
}

pub(super) fn app(fake: Arc<FakeBackend>, picker: &Picker) -> Harness<'static, App> {
    let mut h = build(fake, Box::new(picker.clone()), TEST_SIZE, 1.0, false);
    h.run();
    h
}

pub(super) fn click(h: &mut Harness<'static, App>, name: &str) {
    h.get_by_role_and_label(Role::Button, name).click();
    h.run();
}

pub(super) fn publish() -> Vec<project_transfer::input_types::TypedInput> {
    vec![typed("INPUT_NOTES", "file"), typed("INPUT_SHOTS", "files")]
}

#[test]
fn a_remote_chain_counts_the_files_of_all_its_steps_before_closing() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        crate::ui_support::chains::offered(s);
        let c = &mut s.remote_commands.get_mut(&DESKTOP).unwrap()[0];
        let outline = c.chain.as_mut().unwrap();
        outline.chain = outline
            .chain
            .map(|_, step| {
                let mut step = step.clone();
                if !step.input_types.is_empty() {
                    step.input_types = vec![typed("INPUT_ENV", "files")];
                }
                Ok::<_, ()>(step)
            })
            .unwrap();
    });
    let dir = tempfile::tempdir().unwrap();
    let files: Vec<_> = (0..51)
        .map(|n| dir.path().join(format!("{n}.txt")))
        .collect();
    for path in &files {
        std::fs::write(path, "").unwrap();
    }
    let picker = Picker::default();
    picker.queue(&files.iter().map(|p| p.as_path()).collect::<Vec<_>>());
    let mut h = app(fake.clone(), &picker);
    let click = super::chains::click;
    click(&mut h, "Run Release");
    click(&mut h, "Add files… for Env of step 2.2");
    h.get_by_label_contains("This chain would send 102 files");
    assert!(
        h.get_all_by_label("Run Release")
            .last()
            .unwrap()
            .accesskit_node()
            .is_disabled()
    );
    assert!(fake.actions().is_empty());
    click(&mut h, "Remove 0.txt from Env of step 3");
    click(&mut h, "Remove 1.txt from Env of step 3");
    click(&mut h, "Run Release");
    assert!(matches!(
        fake.actions().as_slice(),
        [Action::RunRemote { .. }]
    ));
}

#[test]
fn files_are_chosen_listed_and_taken_off_before_the_run() {
    let dir = tempfile::tempdir().unwrap();
    let [notes, a, b] = prepared(dir.path());
    let (fake, c) = with_release(LINE, publish());
    let picker = Picker::default();
    picker.queue(&[&notes]);
    picker.queue(&[&a, &b]);
    // Chosen again, a file isn't listed twice.
    picker.queue(&[&b]);
    let mut h = app(fake.clone(), &picker);
    open_run(&mut h);
    h.get_by_label(
        "One file, up to 1.0 GB. The command gets a copy of it, removed when the command ends.",
    );
    click(&mut h, "Choose a file… for Notes");
    click(&mut h, "Add files… for Shots");
    click(&mut h, "Add files… for Shots");
    assert_eq!(
        *picker.asked.lock().unwrap(),
        [
            ("Choose a file for Notes".to_string(), false),
            ("Choose files for Shots".to_string(), true),
            ("Choose files for Shots".to_string(), true),
        ]
    );
    // With one chosen, the button says the next replaces it.
    h.get_by_role_and_label(Role::Button, "Choose another file… for Notes");
    until_read(&mut h, &fake.snapshot().previews);
    for (name, what) in [
        ("notes.md", "Text, 1 line · 6 bytes"),
        ("a.png", "Can't be shown here · 1.5 KB"),
        ("b.png", "Can't be shown here · 20 bytes"),
    ] {
        h.get_by_label(name);
        h.get_by_label(what);
    }
    h.get_by_label_contains("Any number of files, up to 100 and 1.0 GB in all.");
    // Over the list, which many files make long.
    let total = h.get_by_label("2 files, 1.5 KB").rect();
    let button = h.get_by_label("Add files… for Shots").rect();
    assert!(total.left() > button.right() && button.y_range().contains(total.center().y));
    click(&mut h, "Remove a.png from Shots");
    assert!(h.query_by_label("a.png").is_none());
    // Its card says how large a single one is.
    assert!(h.query_by_label_contains("1 file, ").is_none());

    click_last_button(&mut h, "Run Release");
    let sent = fake.actions();
    let [Action::RunCommand(_, id, _, values, files)] = &sent[..] else {
        panic!("{sent:?}");
    };
    assert_eq!(*id, c.id);
    // Nothing is typed for an input that takes files.
    assert!(values.iter().all(|(_, v)| v.is_empty()), "{values:?}");
    assert_eq!(
        *files,
        [
            ("INPUT_NOTES".to_string(), vec![notes]),
            ("INPUT_SHOTS".to_string(), vec![b]),
        ]
    );
    assert_eq!(h.state().view.sheet, Sheet::None);
}

#[test]
fn a_run_without_the_file_it_needs_says_so_and_stays_open() {
    let (fake, _) = with_release(LINE, publish());
    let picker = Picker::default();
    let mut h = app(fake.clone(), &picker);
    open_run(&mut h);
    // Not before Run is clicked: nothing is wrong yet.
    assert!(h.query_by_label("Choose a file.").is_none());
    // Cancelled, the picker chooses nothing.
    click(&mut h, "Choose a file… for Notes");
    click_last_button(&mut h, "Run Release");
    assert!(fake.actions().is_empty());
    assert!(matches!(h.state().view.sheet, Sheet::RunCommand(_)));
    h.get_by_label("Choose a file.");
}

#[test]
fn files_of_the_same_name_say_where_they_are() {
    let dir = tempfile::tempdir().unwrap();
    let [_, a, _] = prepared(dir.path());
    let other = dir.path().join("old");
    std::fs::create_dir(&other).unwrap();
    let again = other.join("A.png");
    std::fs::write(&again, vec![0u8; 20]).unwrap();
    let (fake, _) = with_release(LINE, publish());
    let picker = Picker::default();
    picker.queue(&[&a, &again]);
    let mut h = app(fake.clone(), &picker);
    open_run(&mut h);
    click(&mut h, "Add files… for Shots");
    let here = dir
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    until_read(&mut h, &fake.snapshot().previews);
    let none = "Can't be shown here";
    h.get_by_label(&format!("{none} · 1.5 KB · in {here}"));
    h.get_by_label(&format!("{none} · 20 bytes · in old"));
    // The whole path, for a keyboard and a screen reader too.
    let remove = h.get_by_label("Remove A.png in old from Shots");
    let told = remove.accesskit_node().description().unwrap_or_default();
    assert_eq!(told, again.display().to_string());
    click(&mut h, "Remove A.png in old from Shots");
    h.get_by_label("a.png");
    h.get_by_label(&format!("{none} · 1.5 KB"));
}

#[test]
fn a_file_that_went_after_it_was_chosen_keeps_the_command_from_running() {
    let dir = tempfile::tempdir().unwrap();
    let [notes, a, _] = prepared(dir.path());
    let (fake, _) = with_release(LINE, publish());
    let picker = Picker::default();
    picker.queue(&[&notes]);
    picker.queue(&[&a]);
    let mut h = app(fake.clone(), &picker);
    open_run(&mut h);
    click(&mut h, "Choose a file… for Notes");
    click(&mut h, "Add files… for Shots");
    until_read(&mut h, &fake.snapshot().previews);
    std::fs::remove_file(&a).unwrap();
    click_last_button(&mut h, "Run Release");
    assert!(fake.actions().is_empty());
    h.get_by_label(&format!("There is no file at `{}`.", a.display()));
}

/// Desktop Swift Heron's `API token`, taking files, as a computer that
/// runs `os` offers it.
fn offered(os: Os) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        remote::offered(s, "./token.sh \"$INPUT_NOTES\" \"$INPUT_SHOTS\"");
        let all = s.remote_commands.get_mut(&DESKTOP).unwrap();
        all[0].input_types = publish();
        all[0].os = os;
    });
    fake
}

fn open_token(h: &mut Harness<'static, App>) {
    h.get_by_label("Run API token").click();
    h.run();
}

#[test]
fn files_for_another_computer_are_sent_with_the_run() {
    let dir = tempfile::tempdir().unwrap();
    let [notes, a, _] = prepared(dir.path());
    let fake = offered(Os::Linux);
    let picker = Picker::default();
    picker.queue(&[&notes]);
    picker.queue(&[&a]);
    let mut h = app(fake.clone(), &picker);
    open_token(&mut h);
    h.get_by_label("The values go to Desktop Swift Heron, which runs the command with them.");
    click(&mut h, "Choose a file… for Notes");
    click(&mut h, "Add files… for Shots");
    h.get_by_label(
        "The values and copies of the files go to Desktop Swift Heron, which runs the command \
         with them.",
    );
    until_read(&mut h, &fake.snapshot().previews);
    click_last_button(&mut h, "Run API token");
    let project = fake.snapshot().projects[0].id;
    assert_eq!(
        fake.actions(),
        vec![Action::RunRemote {
            peer: DESKTOP,
            run: RunOf {
                project,
                command: TOKEN,
                chain: None,
                inputs: vec![
                    ("INPUT_NOTES".into(), String::new()),
                    ("INPUT_SHOTS".into(), String::new()),
                ],
            },
            files: vec![
                ("INPUT_NOTES".into(), vec![notes]),
                ("INPUT_SHOTS".into(), vec![a]),
            ],
        }]
    );
}

// Not on Windows, where older versions take `con.md` for the console, so
// the file can't be made there.
#[cfg(not(windows))]
#[test]
fn names_are_held_to_the_rules_of_the_computer_that_runs_the_command() {
    let dir = tempfile::tempdir().unwrap();
    let notes = dir.path().join("con.md");
    std::fs::write(&notes, "ready\n").unwrap();
    let picker = Picker::default();
    picker.queue(&[&notes]);
    let fake = offered(Os::Windows);
    let mut h = app(fake.clone(), &picker);
    open_token(&mut h);
    click(&mut h, "Choose a file… for Notes");
    // Said at once, before Run.
    h.get_by_label_contains(
        "con.md` has a name Windows keeps for a device, and the command runs on Windows. Rename \
         the file, then try again.",
    );
    until_read(&mut h, &fake.snapshot().previews);
    click_last_button(&mut h, "Run API token");
    assert!(fake.actions().is_empty());
}
