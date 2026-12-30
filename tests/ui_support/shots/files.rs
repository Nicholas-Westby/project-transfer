//! Inputs that take files: chosen in a run sheet, with what is wrong with
//! them, and on their way to the computer that runs the command.

use super::FakeBackend;
use crate::ui_support::remote::{self, DESKTOP, TOKEN};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::commands::command_hash;
use project_transfer::core::{CommandRun, RunStatus};
use project_transfer::input_types::{InputType, TypedInput};
use project_transfer::model::{Command, Os, ThemeChoice};
use project_transfer::ui::App;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;

type Window = Harness<'static, App>;

const LINE: &str = "gh pr create --title \"$INPUT_TITLE\" --body-file \"$INPUT_BODY\" && \
                    ./attach-shots.sh \"$INPUT_SCREENSHOTS\"";

thread_local! {
    /// What the picker hands out next, one choice at a time.
    static PICKED: RefCell<VecDeque<Vec<PathBuf>>> = RefCell::default();
}

/// The files the picker hands out next: none, unless a shot queued some.
pub(super) fn picked() -> Vec<PathBuf> {
    PICKED.with(|p| p.borrow_mut().pop_front().unwrap_or_default())
}

fn will_pick(files: &[&Path]) {
    let files = files.iter().map(|p| p.to_path_buf()).collect();
    PICKED.with(|p| p.borrow_mut().push_back(files));
}

fn typed(var: &str, id: &str) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    }
}

fn types() -> Vec<TypedInput> {
    vec![
        typed("INPUT_TITLE", "line"),
        typed("INPUT_BODY", "file"),
        typed("INPUT_SCREENSHOTS", "files"),
    ]
}

/// A pull request's description and screenshots, as an agent might have
/// left them; `twice` adds a second `login.png` from another folder.
fn prepared(dir: &Path, twice: bool) -> Vec<PathBuf> {
    let write = |rel: &str, bytes: usize| {
        let at = dir.join(rel);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, vec![b'x'; bytes]).unwrap();
        at
    };
    let mut all = vec![
        write("pr/description.md", 1_240),
        write("pr/shots/login.png", 245_310),
        write("pr/shots/login-error.png", 198_020),
        write("pr/shots/home.png", 312_640),
    ];
    if twice {
        all.push(write("pr/old/login.png", 240_100));
    }
    all
}

/// The seed with an Open a pull request command here.
fn here() -> Arc<FakeBackend> {
    let mut c = Command {
        id: uuid::Uuid::from_u128(52),
        label: "Open a pull request".into(),
        line: LINE.into(),
        description: String::new(),
        input_types: types(),
        created_on: Os::current(),
        updated_at_ms: 1,
        deleted: false,
        chain: None,
        minimum_s: None,
        last_run_hash: None,
        linked_to: None,
        remote: None,
    };
    c.last_run_hash = Some(command_hash(&c));
    let f = FakeBackend::seeded();
    f.update(|s| s.projects[0].commands.push(c));
    f
}

/// The seed with Desktop Swift Heron opening pull requests for this
/// computer.
fn there() -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(|s| {
        remote::offered(s, LINE);
        let pr = &mut s.remote_commands.get_mut(&DESKTOP).unwrap()[0];
        pr.label = "Open a pull request".into();
        pr.description = "Opens a pull request with the description and screenshots it is \
                          given."
            .into();
        pr.input_types = types();
    });
    f
}

fn click(h: &mut Window, label: &str) {
    let all = h.get_all_by_role_and_label(Role::Button, label);
    all.last().unwrap().click_accesskit();
    h.run_ok();
}

fn type_into(h: &mut Window, field: &str, text: &str) {
    let f = h.get_by_role_and_label(Role::TextInput, field);
    f.focus();
    f.type_text(text);
    h.run_ok();
}

/// Chooses the description and every screenshot in `files`.
fn choose(h: &mut Window, files: &[PathBuf]) {
    will_pick(&[&files[0]]);
    click(h, "Choose a file… for Body");
    let shots: Vec<&Path> = files[1..].iter().map(PathBuf::as_path).collect();
    will_pick(&shots);
    click(h, "Add files… for Screenshots");
}

fn shot(dir: &Path, name: &str, fake: Arc<FakeBackend>, setup: impl FnOnce(&mut Window)) {
    let mut h = super::window(fake, [1100.0, 1040.0]);
    h.run_ok();
    setup(&mut h);
    h.run_ok();
    super::finish(dir, name, &mut h);
}

pub fn all(dir: &Path) {
    let files = tempfile::tempdir().unwrap();
    let chosen = prepared(files.path(), false);
    shot(dir, "17n-run-files-chosen", here(), |h| {
        click(h, "Run Open a pull request");
        type_into(h, "Title", "Fix the login page");
        choose(h, &chosen);
    });
    let twice = prepared(files.path(), true);
    shot(dir, "17o-run-files-problems", here(), |h| {
        click(h, "Run Open a pull request");
        let shots: Vec<&Path> = twice[1..].iter().map(PathBuf::as_path).collect();
        will_pick(&shots);
        click(h, "Add files… for Screenshots");
        click(h, "Run Open a pull request");
    });
    let light = there();
    light.update(|s| s.me.theme = ThemeChoice::Light);
    shot(dir, "17p-run-remote-files-light", light, |h| {
        click(h, "Run Open a pull request");
        type_into(h, "Title", "Fix the login page");
        choose(h, &chosen);
    });
    let sending = there();
    sending.update(|s| {
        let run = CommandRun {
            id: uuid::Uuid::new_v4(),
            lines: Vec::new(),
            status: RunStatus::Running,
            input: None,
            asked_by: None,
            by_program: false,
            waiting: true,
            gated: false,
            sending: Some((120_400_000, 310_000_000)),
            at: None,
            clock: Default::default(),
        };
        s.remote_runs
            .insert((DESKTOP, s.projects[0].id, TOKEN), run);
    });
    shot(dir, "17q-run-remote-files-sending", sending, |_| {});
}
