//! One copy of the app for a driver: a real core on this computer's
//! loopback address, and its window laid out and drawn with no window on
//! the desktop, so nothing of it reaches the screen, the pointer, the
//! keyboard, the clipboard or the speakers of whoever works here.

use super::super::{SIZE, parts, pixels};
use egui::{Event, OutputCommand, Pos2, ViewportId};
use egui_kittest::Harness;
use egui_system_font_provider::SystemFontProvider;
use project_transfer::core::{Action, AppCore, ControlPort, HostSearch, StartOptions};
use project_transfer::store::Store;
use project_transfer::ui::{App, FolderPicker};
use project_transfer::update::Updates;
use std::collections::VecDeque;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// What a frame adds to a copy's clock, in seconds. Three frames make a
/// click, which so fits well inside the second a proposal's Accept waits.
pub const FRAME: f32 = 0.05;

/// As many frames as a copy gets to come to rest after a command.
const REST: usize = 20;

type Shared<T> = Arc<Mutex<T>>;

fn lock<T>(shared: &Shared<T>) -> std::sync::MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Copy {
    pub h: Harness<'static, App>,
    core: Arc<AppCore>,
    picks: Shared<VecDeque<Vec<PathBuf>>>,
    /// What the app gave the system since a command last told of it:
    /// text for the clipboard, a link to open, a picker's question.
    handed: Shared<Vec<String>>,
    /// When and where the pointer last let go, by the copy's clock.
    pub let_go: Option<(f64, Pos2)>,
}

/// Answers the app's folder and file pickers from what the driver was
/// told to pick, where the app would open a dialog of the system's.
struct Picks {
    answers: Shared<VecDeque<Vec<PathBuf>>>,
    handed: Shared<Vec<String>>,
}

impl Picks {
    fn answer(&self, title: &str) -> Vec<PathBuf> {
        let next = lock(&self.answers).pop_front();
        let said = match &next {
            Some(paths) if !paths.is_empty() => {
                let all: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
                format!("answered {}", all.join(" | "))
            }
            Some(_) => "cancelled, as told".into(),
            None => "cancelled, as no pick was waiting".into(),
        };
        lock(&self.handed).push(format!("picker {title:?}: {said}"));
        next.unwrap_or_default()
    }
}

impl FolderPicker for Picks {
    fn pick_folder(&self, title: &str) -> Option<PathBuf> {
        self.answer(title).into_iter().next()
    }

    fn pick_files(&self, title: &str, many: bool) -> Vec<PathBuf> {
        let mut all = self.answer(title);
        if !many {
            all.truncate(1);
        }
        all
    }
}

impl Copy {
    /// Starts the copy kept in `dir`, new or as it was left: its data
    /// home, its user's home and its Projects folder are all in there.
    pub fn start(dir: &Path) -> Result<Copy, String> {
        let fresh = !dir.join("home").exists();
        for part in ["home", "user", "Dev"] {
            let made = std::fs::create_dir_all(dir.join(part));
            made.map_err(|e| format!("Could not make {}: {e}", dir.join(part).display()))?;
        }
        let opts = StartOptions {
            discovery: false,
            bind_ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
            preferred_port: 0,
            home: Some(dir.join("user")),
            hosts: HostSearch::Off,
            updates: Updates::Off,
            control: ControlPort::At(0),
            program: Some(env!("CARGO_BIN_EXE_project-transfer").into()),
            pace: Default::default(),
        };
        let store = Store::open_at(dir.join("home")).map_err(|e| format!("{e:#}"))?;
        // Without a window's context a core plays no sound.
        let core = AppCore::start_with(store, None, opts).map_err(|e| format!("{e:#}"))?;
        let core = Arc::new(core);
        if fresh {
            // A new data home starts with the Projects folder of whoever
            // runs it, which no test may write to.
            core.act(Action::SetProjectsFolder(dir.join("Dev")));
            core.settle();
        }
        let (picks, handed) = (Shared::default(), Shared::default());
        let picker = Picks {
            answers: Arc::clone(&picks),
            handed: Arc::clone(&handed),
        };
        // The renderer is set up at once, not at the first frame.
        pixels::one_at_a_time();
        let (renderer, state) = parts::renderer();
        let backend = core.clone();
        let mut h = Harness::builder()
            .with_size(SIZE)
            .with_step_dt(FRAME)
            // A name from another computer may be in any script: drawn
            // with a font of the system's, as the window draws it, or as
            // a box, where kittest would stop the test.
            .allow_missing_glyphs()
            .renderer(renderer)
            .build_eframe(move |cc| {
                cc.egui_ctx
                    .add_font_provider(Arc::new(SystemFontProvider::new()));
                App::new(backend, Box::new(picker))
            });
        parts::keep(&h, state);
        // As a graphics card has it. By egui's own guess large pictures
        // would show as smaller copies.
        h.input_mut().max_texture_side = Some(8_192);
        let mut copy = Copy {
            h,
            core,
            picks,
            handed,
            let_go: None,
        };
        // The first frame only loads fonts, and the layout settles over
        // a few more.
        copy.step(6);
        Ok(copy)
    }

    pub fn port(&self) -> u16 {
        self.core.port()
    }

    /// The copy's clock: the seconds its frames have added up to.
    pub fn time(&self) -> f64 {
        self.h.ctx.input(|i| i.time)
    }

    /// Runs `frames` frames, keeping what the app hands the system in
    /// each: a frame's output is gone with the next.
    pub fn step(&mut self, frames: usize) {
        for _ in 0..frames {
            self.h.step();
            let mut handed = lock(&self.handed);
            for command in &self.h.output().platform_output.commands {
                match command {
                    OutputCommand::CopyText(text) => handed.push(format!("copied: {text:?}")),
                    OutputCommand::CopyImage(_) => handed.push("copied: an image".into()),
                    OutputCommand::OpenUrl(open) => handed.push(format!("opened: {}", open.url)),
                    // The selection a pointer made, which only X11 keeps.
                    OutputCommand::TextSelectionSettled(_) => {}
                }
            }
        }
    }

    /// One event, in a frame of its own, as a window gets them.
    pub fn send(&mut self, event: Event) {
        self.h.event(event);
        self.step(1);
    }

    /// Lets the core do what the window asked of it, then runs frames
    /// until the window asks for no more, or `REST` of them: a spinner
    /// asks for ever. What the core starts in the background, such as a
    /// transfer, is for `until` to wait for.
    pub fn rest(&mut self) {
        self.core.settle();
        for _ in 0..REST {
            self.step(1);
            let root = self.h.output().viewport_output.get(&ViewportId::ROOT);
            if !root.is_some_and(|v| v.repaint_delay.is_zero()) {
                break;
            }
        }
    }

    pub fn pick(&mut self, paths: Vec<PathBuf>) {
        lock(&self.picks).push_back(paths);
    }

    /// What the app handed the system since this was last asked. A copy
    /// without a window starts no file manager: it tells the command.
    pub fn handed(&mut self) -> Vec<String> {
        let mut all = std::mem::take(&mut *lock(&self.handed));
        let shown = self.core.shown();
        all.extend(shown.iter().map(|line| format!("opened: {line}")));
        all
    }
}
