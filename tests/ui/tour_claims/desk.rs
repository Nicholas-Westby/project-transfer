//! A computer of a proof with its window over the real core, laid out and
//! never on the desktop. A proof does there what a user would, then looks at
//! what shows and what is on the disks.

use crate::core_support::start;
use crate::ui_support::a11y::{name, nodes};
use crate::ui_support::{TEST_SIZE, build};
use egui::accesskit::{self, Role};
use egui::{Key, Modifiers, OutputCommand, Pos2, Rect};
use egui_kittest::kittest::NodeT;
use egui_kittest::{Harness, Node};
use project_transfer::core::{Action, AppCore, RunStatus, TransferState, UiState};
use project_transfer::model::{CommandId, InstanceId, ProjectId};
use project_transfer::ui::{App, FolderPicker, Sheet};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tempfile::TempDir;

/// Answers with what a proof has ready, where the app would open a dialog
/// of the system's.
#[derive(Clone, Default)]
struct Picks(Arc<Mutex<VecDeque<PathBuf>>>);

impl FolderPicker for Picks {
    fn pick_folder(&self, _title: &str) -> Option<PathBuf> {
        self.0.lock().unwrap().pop_front()
    }

    fn pick_files(&self, _title: &str, _many: bool) -> Vec<PathBuf> {
        self.pick_folder("").into_iter().collect()
    }
}

/// A computer with its window.
pub struct Desk {
    pub h: Harness<'static, App>,
    pub core: Arc<AppCore>,
    picks: Picks,
    /// What the window last put on the clipboard.
    pub copied: Option<String>,
    _saved: Saved,
    // The last to go: the core still writes there.
    pub dir: TempDir,
}

/// Goes once the core did what a proof last asked of it. A setting that it
/// saves after that would leave its folder behind.
struct Saved(Arc<AppCore>);

impl Drop for Saved {
    fn drop(&mut self) {
        // A proof that failed says so at once.
        if !std::thread::panicking() {
            self.0.settle();
        }
    }
}

impl Desk {
    /// A computer that is paired with none.
    pub fn alone() -> Desk {
        let dir = TempDir::new().unwrap();
        Desk::over(start(dir.path()), dir)
    }

    pub fn over(core: AppCore, dir: TempDir) -> Desk {
        let (core, picks) = (Arc::new(core), Picks::default());
        let h = build(core.clone(), Box::new(picks.clone()), TEST_SIZE, 1.0, false);
        Desk {
            h,
            picks,
            copied: None,
            _saved: Saved(core.clone()),
            core,
            dir,
        }
    }

    /// The app quit: its core ends with the window.
    pub fn quit(self) -> TempDir {
        self.dir
    }

    pub fn state(&self) -> MutexGuard<'_, UiState> {
        self.core.state()
    }

    pub fn id(&self) -> InstanceId {
        self.state().me.id
    }

    /// Has the core do `what` and the window show it.
    pub fn act(&mut self, what: Action) {
        self.core.act(what);
        self.rest();
    }

    /// Chooses the command's name, and Run in the sheet that a new one opens.
    pub fn run(&mut self, label: &str) {
        let name = format!("Run {label}");
        self.press(&name);
        if matches!(self.h.state().view.sheet, Sheet::RunCommand(_)) {
            self.press(&name);
        }
    }

    /// Waits for the end of the last run of `command`, which has to go well.
    pub fn ended(&mut self, command: CommandId) {
        let status = |d: &Desk| {
            let s = d.state();
            s.command_runs.get(&command).map(|r| r.status.clone())
        };
        self.until("the run to end", |d| {
            status(d).is_some_and(|s| s != RunStatus::Running)
        });
        assert_eq!(status(self), Some(RunStatus::Exited(Some(0))));
    }

    /// Shows the page of `project`.
    pub fn show(&mut self, project: ProjectId) {
        self.h.state_mut().view.selected = Some(project);
        self.rest();
    }

    /// The next folder that the app asks for.
    pub fn pick(&self, rel: &str) -> PathBuf {
        let start = self.path().to_path_buf();
        let folder = rel.split('/').fold(start, |at, part| at.join(part));
        std::fs::create_dir_all(&folder).unwrap();
        self.picks.0.lock().unwrap().push_back(folder.clone());
        folder
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.h.step();
            for c in &self.h.output().platform_output.commands {
                if let OutputCommand::CopyText(text) = c {
                    self.copied = Some(text.clone());
                }
            }
        }
    }

    /// Lets the window hand on what was typed or pressed, the core do what is
    /// asked of it and the window show that. A comparison is waited for, as
    /// what it finds moves the buttons under it, away from a click.
    pub fn rest(&mut self) {
        self.frames(1);
        self.core.settle();
        let compares = |d: &Desk| matches!(d.state().transfer, TransferState::Preparing);
        self.until("the comparison", |d| !compares(d));
        self.frames(1);
    }

    /// Draws frames until `f` holds. The limit only ends a proof that hangs.
    pub fn until(&mut self, what: &str, f: impl Fn(&Desk) -> bool) {
        let end = Instant::now() + Duration::from_secs(120);
        while !f(self) {
            assert!(
                Instant::now() < end,
                "timed out waiting for {what}:\n{}",
                self.all()
            );
            std::thread::sleep(Duration::from_millis(10));
            self.frames(1);
        }
        self.frames(4);
    }

    /// Everything the window says, for a proof that fails.
    pub fn all(&self) -> String {
        let mut all: Vec<String> = nodes(&self.h).iter().map(name).collect();
        all.retain(|n| !n.is_empty());
        all.dedup();
        all.join("\n")
    }

    /// Whether something in the window says `text`.
    pub fn says(&self, text: &str) -> bool {
        nodes(&self.h).iter().any(|n| name(n).contains(text))
    }

    /// Whether something in the window says `text` and no more.
    pub fn has(&self, text: &str) -> bool {
        nodes(&self.h).iter().any(|n| name(n) == text)
    }

    /// Where the window says just `text`.
    pub fn place(&self, text: &str) -> Rect {
        let all = nodes(&self.h);
        let found = all.iter().rfind(|n| name(n) == text);
        found
            .unwrap_or_else(|| panic!("no {text} in\n{}", self.all()))
            .rect()
    }

    /// What stands right under `text`, from the same edge on.
    pub fn under(&self, text: &str) -> String {
        let over = self.place(text);
        let mut all = nodes(&self.h);
        all.retain(|n| !name(n).is_empty() && n.accesskit_node().raw_bounds().is_some());
        all.retain(|n| {
            let at = n.rect();
            (at.left() - over.left()).abs() < 2.0 && at.top() >= over.bottom() - 1.0
        });
        let top = |n: &Node<'_>| n.rect().top();
        let next = all.iter().min_by(|a, b| top(a).total_cmp(&top(b)));
        next.map(name).unwrap_or_default()
    }

    /// Where the window names a folder of this kind: its path ends in `rel`.
    pub fn folder(&self, rel: &str) -> Option<Rect> {
        let end = rel.replace('/', std::path::MAIN_SEPARATOR_STR);
        let all = nodes(&self.h);
        let first = all.iter().find(|n| name(n).ends_with(&end))?;
        Some(first.rect())
    }

    /// The last control whose name is as `f` has it: one of a sheet comes
    /// after those under it.
    pub fn control(&self, f: impl Fn(&str) -> bool) -> Option<Node<'_>> {
        let works = |n: &Node<'_>| {
            let n = n.accesskit_node();
            let takes_clicks = n.data().supports_action(accesskit::Action::Click);
            takes_clicks && n.role() != Role::Label || n.is_text_input()
        };
        let mut all = nodes(&self.h);
        all.retain(|n| works(n) && f(&name(n)));
        all.pop()
    }

    /// The same, if it can be pressed just now.
    pub fn on(&self, f: impl Fn(&str) -> bool) -> Option<Node<'_>> {
        self.control(f)
            .filter(|n| !n.accesskit_node().is_disabled())
    }

    /// Where to press what is called as `f` has it, once that can be done: a
    /// control can be off while what was pressed before is at work.
    fn at(&mut self, what: &str, f: impl Fn(&str) -> bool) -> Pos2 {
        if self.on(&f).is_none() {
            self.until(what, |d| d.on(&f).is_some());
        }
        self.on(&f).unwrap().scroll_to_me();
        self.frames(3);
        self.on(&f).unwrap().rect().center()
    }

    fn click(&mut self, what: &str, f: impl Fn(&str) -> bool) {
        let at = self.at(what, f);
        self.click_at(at);
    }

    /// Clicks what is there, whatever it is.
    pub fn click_at(&mut self, at: Pos2) {
        self.h.hover_at(at);
        self.frames(1);
        for pressed in [true, false] {
            self.h.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            self.frames(1);
        }
        self.rest();
    }

    /// Clicks the control called `name`.
    pub fn press(&mut self, name: &str) {
        self.click(name, |n| n == name);
    }

    /// The same for a name that only starts like this.
    pub fn press_like(&mut self, start: &str) {
        self.click(start, |n| n.starts_with(start));
    }

    /// Types `text` into `field`, in place of what it holds.
    pub fn enter(&mut self, field: &str, text: &str) {
        self.press(field);
        self.h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        self.frames(1);
        self.h.event(egui::Event::Text(text.into()));
        self.rest();
    }

    pub fn key(&mut self, key: Key) {
        self.h.key_press(key);
        self.rest();
    }

    /// What `field` holds.
    pub fn value(&self, field: &str) -> Option<String> {
        self.control(|n| n == field)?.value()
    }

    /// Whether the box called `name` is ticked.
    pub fn ticked(&self, name: &str) -> bool {
        let r#box = self.control(|n| n == name).expect("a box");
        r#box.accesskit_node().toggled() == Some(accesskit::Toggled::True)
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }
}
