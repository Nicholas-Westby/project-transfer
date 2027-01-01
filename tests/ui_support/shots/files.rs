//! Inputs that take files: chosen in a run sheet, with what shows of them
//! and what is wrong with them, and on their way to the computer that runs
//! the command.

use super::FakeBackend;
use crate::ui_support::remote::{self, DESKTOP, TOKEN};
use crate::ui_support::{pictures, run_files};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::commands::command_hash;
use project_transfer::core::{CommandRun, RunStatus};
use project_transfer::input_types::{InputType, TypedInput};
use project_transfer::model::{Command, Os, ThemeChoice};
use project_transfer::ui::{App, Backend};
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

const DESCRIPTION: &str = "\
Sign in with a code instead of a password.

- The login page asks for the code that the app shows.
- A wrong code says so under the field, and the field keeps what was typed.

To try it, run `cargo run -- --demo` and sign in as `gardener`.
";

/// A pull request's description and screenshots, as an agent might have
/// left them, and a second `login.png` from another folder.
fn prepared() -> [PathBuf; 5] {
    let dir = run_files::folder().join("pr");
    let write = |name: &str, bytes: &[u8]| run_files::write(&dir, name, bytes);
    [
        write("description.md", DESCRIPTION.as_bytes()),
        write("shots/login.png", &pictures::login(false)),
        write("shots/login-error.png", &pictures::login(true)),
        write("shots/home.png", &pictures::plan()),
        write("old/login.png", &pictures::login(false)),
    ]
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
        confirm: false,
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
    let previews = fake.snapshot().previews;
    let mut h = super::window(fake, [1100.0, 1040.0]);
    h.run_ok();
    setup(&mut h);
    run_files::until_read(&mut h, &previews);
    super::finish(dir, name, &mut h);
}

pub fn all(dir: &Path) {
    let twice = prepared();
    let chosen = &twice[..4];
    shot(dir, "17n-run-files-chosen", here(), |h| {
        click(h, "Run Open a pull request");
        type_into(h, "Title", "Fix the login page");
        choose(h, chosen);
    });
    shot(dir, "17o-run-files-problems", here(), |h| {
        click(h, "Run Open a pull request");
        let shots: Vec<&Path> = twice[1..].iter().map(PathBuf::as_path).collect();
        will_pick(&shots);
        click(h, "Add files… for Screenshots");
        click(h, "Run Open a pull request");
    });
    // Of a long text the start, and what comes after it.
    for (name, theme) in [
        ("17n-run-files-long-text", ThemeChoice::Dark),
        ("17n-run-files-long-text-light", ThemeChoice::Light),
    ] {
        let fake = here();
        fake.update(|s| s.me.theme = theme);
        let previews = fake.snapshot().previews;
        shot(dir, name, fake, |h| {
            let log: Vec<String> = (1..=2_000)
                .map(|n| format!("bed {n}: watered in {} s", 7 + n * 13 % 40))
                .collect();
            let dir = run_files::folder().join("pr");
            let log = run_files::write(&dir, "watering.log", log.join("\n").as_bytes());
            click(h, "Run Open a pull request");
            choose(h, &[log, chosen[1].clone(), chosen[3].clone()]);
            click(h, "View watering.log for Body");
            run_files::until_read(h, &previews);
            let rest = "Show all 2,000 lines of watering.log for Body";
            h.get_by_label(rest).scroll_to_me();
            h.run_ok();
        });
    }
    let light = there();
    light.update(|s| s.me.theme = ThemeChoice::Light);
    shot(dir, "17p-run-remote-files-light", light, |h| {
        click(h, "Run Open a pull request");
        type_into(h, "Title", "Fix the login page");
        choose(h, chosen);
        click(h, "View description.md for Body");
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
            state: None,
        };
        s.remote_runs
            .insert((DESKTOP, s.projects[0].id, TOKEN), run);
    });
    shot(dir, "17q-run-remote-files-sending", sending, |_| {});
}
