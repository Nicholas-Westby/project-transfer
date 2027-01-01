use super::*;
use crate::store::Store;
use crate::update::Updates;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;

mod alerts;
mod approvals;
mod backup;
mod chains;
mod chains_elsewhere;
mod chains_elsewhere_shared;
mod chains_shared;
mod chains_steps;
mod continuous;
mod control;
mod described;
mod found;
mod general;
mod groups;
mod history_files;
mod ignore;
mod inputs;
mod last_started;
mod listed;
mod names;
mod notifications;
mod offers;
mod pair_again;
mod pair_ran_out;
mod paired;
mod printed;
mod projects;
mod proposals;
mod pull_files;
mod reach;
mod recovery;
mod remote;
mod run_files;
mod run_limits;
mod scratchpad;
mod scratchpad_replace;
mod secrets;
mod shared;
mod sync;
mod times;
mod types;
mod update;
mod viewer;
mod viewer_pictures;

use std::time::{Duration, Instant};

/// Options for a core whose files live in `dir`. Its home is in there too:
/// two cores sharing the real one would place each other's folders back on
/// the originals whenever the temp folder is inside it, as on Windows.
pub(super) fn opts(dir: &Path) -> StartOptions {
    StartOptions {
        discovery: false,
        bind_ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
        preferred_port: 0,
        home: Some(dir.join("user")),
        hosts: HostSearch::Off,
        updates: Updates::Off,
        control: ControlPort::Never,
        program: None,
        pace: Default::default(),
    }
}

pub(super) struct Fixture {
    pub(super) dir: tempfile::TempDir,
    pub(super) core: AppCore,
}

impl Fixture {
    pub(super) fn new() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let core = AppCore::start_with(store_in(dir.path()), None, opts(dir.path())).unwrap();
        Fixture { dir, core }
    }

    pub(super) fn folder(&self, name: &str) -> PathBuf {
        let p = self.dir.path().join("src").join(name);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    pub(super) fn act(&self, a: Action) {
        self.core.act(a);
        self.core.settle();
    }

    pub(super) fn store(&self) -> Store {
        store_in(self.dir.path())
    }

    pub(super) fn project(&self) -> crate::model::Project {
        let s = self.core.state();
        assert_eq!(s.projects.len(), 1);
        s.projects[0].clone()
    }

    pub(super) fn last_activity(&self) -> ActivityLine {
        self.core.state().activity.last().cloned().unwrap()
    }

    pub(super) fn create(&self, name: &str, folder: &str) -> crate::model::Project {
        let folder = self.folder(folder);
        self.act(Action::CreateProject {
            name: name.into(),
            folder,
        });
        self.project()
    }
}

pub(super) fn store_in(dir: &Path) -> Store {
    Store::open_at(dir.join("home")).unwrap()
}

/// Waits until the state is as `f` wants it. The limit only ends a test that
/// hangs: a busy computer can take many seconds over a chain of shells. A
/// command that a test stops has to last longer than this.
pub(super) fn wait_until(core: &AppCore, what: &str, f: impl Fn(&UiState) -> bool) {
    wait_within(core, Duration::from_secs(120), what, f);
}

/// Like `wait_until`, for what the app would come to by itself after a while:
/// it has to come before that, or the test shows nothing.
pub(super) fn wait_soon(core: &AppCore, what: &str, f: impl Fn(&UiState) -> bool) {
    wait_within(core, Duration::from_secs(20), what, f);
}

fn wait_within(core: &AppCore, limit: Duration, what: &str, f: impl Fn(&UiState) -> bool) {
    let end = Instant::now() + limit;
    while Instant::now() < end {
        if f(&core.state()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out waiting for {what}: {:#?}", core.state().activity);
}

#[derive(Clone)]
pub(super) struct Capture(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Capture {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// What `f` writes to the log while it runs on this thread.
pub(super) fn logged(f: impl FnOnce()) -> String {
    // With one subscriber in all, tracing asks the thread that comes to a
    // line first whether anybody wants it, and has every other thread go by
    // that. A test beside this one wants none. With two it asks them both.
    static OTHER: std::sync::OnceLock<tracing::Dispatch> = std::sync::OnceLock::new();
    OTHER.get_or_init(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::new()));
    let log = Capture(Default::default());
    let sink = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || sink.clone())
        .with_ansi(false)
        .finish();
    tracing::subscriber::with_default(subscriber, f);
    String::from_utf8(log.0.lock().unwrap().clone()).unwrap()
}
