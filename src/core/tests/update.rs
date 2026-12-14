//! Updating, driven through the core over a local server and an installer
//! that builds nothing.

use super::*;
use crate::update::run::{Marker, write_marker};
use crate::update::testing::{TestServer, fake_broken_build, fake_installer, offer, source};
use crate::update::{Installer, Setup, UpdateOptions, Updates, Version};

const RUST: &str = "Updating needs Rust, which this computer doesn't have. Install it from \
                    rustup.rs, then reopen Project Transfer.";

struct Updating {
    dir: tempfile::TempDir,
    core: AppCore,
}

impl Updating {
    fn start(
        server: &TestServer,
        installer: Result<Installer, String>,
        me: Version,
        first_check: Option<Duration>,
    ) -> Updating {
        let dir = tempfile::tempdir().unwrap();
        Updating::start_in(dir, server, installer, me, first_check)
    }

    fn start_in(
        dir: tempfile::TempDir,
        server: &TestServer,
        installer: Result<Installer, String>,
        me: Version,
        first_check: Option<Duration>,
    ) -> Updating {
        let updates = Updates::On(Box::new(UpdateOptions {
            source: source(server),
            version: me,
            setup: Setup::Given(installer),
            scratch: dir.path().join("scratch"),
            first_check,
        }));
        let o = StartOptions {
            updates,
            ..opts(dir.path())
        };
        let core = AppCore::start_with(store_in(dir.path()), None, o).unwrap();
        Updating { dir, core }
    }

    /// Waits for the update state to satisfy `f`, and returns it.
    fn wait(&self, what: &str, f: impl Fn(&UpdateState) -> bool) -> UpdateState {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let now = self.core.state().update.clone();
            if f(&now) {
                return now;
            }
            assert!(Instant::now() < end, "never {what}: {now:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn texts(&self) -> Vec<String> {
        let s = self.core.state();
        s.activity.iter().map(|l| l.text.clone()).collect()
    }

    fn leftovers(&self) -> Vec<PathBuf> {
        let scratch = self.dir.path().join("scratch");
        let Ok(dir) = std::fs::read_dir(scratch) else {
            return Vec::new();
        };
        dir.map(|e| e.unwrap().path()).collect()
    }
}

#[test]
fn a_copy_that_does_not_update_never_looks() {
    let f = Fixture::new();
    f.act(Action::CheckForUpdate);
    f.act(Action::InstallUpdate);
    assert_eq!(f.core.state().update, UpdateState::Off);
}

#[test]
fn a_check_finds_a_newer_version() {
    let server = TestServer::start();
    offer(&server, "0.1.95");
    let u = Updating::start(&server, Ok(fake_installer(0)), Version(0, 1, 94), None);
    u.wait("ready", |s| *s == UpdateState::Ready);
    assert_eq!(server.hits(), 0, "nothing is asked until a check");
    u.core.act(Action::CheckForUpdate);
    u.wait("found", |s| *s == UpdateState::Available("0.1.95".into()));
    let found = "Project Transfer 0.1.95 is available. This computer has 0.1.94.";
    assert!(u.texts().contains(&found.to_string()), "{:?}", u.texts());
}

#[test]
fn a_check_finds_nothing_newer() {
    let server = TestServer::start();
    offer(&server, "0.1.94");
    let u = Updating::start(&server, Ok(fake_installer(0)), Version(0, 1, 94), None);
    u.wait("ready", |s| *s == UpdateState::Ready);
    u.core.act(Action::CheckForUpdate);
    u.wait("up to date", |s| matches!(s, UpdateState::Latest { .. }));
    assert!(u.texts().iter().all(|t| !t.contains("available")));
}

#[test]
fn the_start_looks_by_itself() {
    let server = TestServer::start();
    offer(&server, "0.1.95");
    let first = Some(Duration::from_millis(50));
    let u = Updating::start(&server, Ok(fake_installer(0)), Version(0, 1, 94), first);
    u.wait("found", |s| *s == UpdateState::Available("0.1.95".into()));
    assert_eq!(server.hits(), 1);
}

#[test]
fn an_automatic_check_that_fails_stays_quiet() {
    // Nothing is served, so the check gets a 404.
    let server = TestServer::start();
    let first = Some(Duration::ZERO);
    let u = Updating::start(&server, Ok(fake_installer(0)), Version(0, 1, 94), first);
    let s = u.wait("failed", |s| matches!(s, UpdateState::CheckFailed(_)));
    let UpdateState::CheckFailed(why) = s else {
        unreachable!()
    };
    assert!(why.contains("404"), "{why}");
    assert!(
        u.texts().iter().all(|t| !t.contains("404")),
        "{:?}",
        u.texts()
    );
}

#[test]
fn a_copy_that_cannot_update_never_asks() {
    let server = TestServer::start();
    offer(&server, "0.1.95");
    let first = Some(Duration::ZERO);
    let u = Updating::start(&server, Err(RUST.into()), Version(0, 1, 94), first);
    u.wait("unable", |s| *s == UpdateState::Unable(RUST.into()));
    u.core.act(Action::CheckForUpdate);
    u.core.settle();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(server.hits(), 0);
    assert_eq!(u.core.state().update, UpdateState::Unable(RUST.into()));
}

#[test]
fn a_failed_install_says_why_and_cleans_up() {
    let server = TestServer::start();
    offer(&server, "0.1.95");
    let u = Updating::start(&server, Ok(fake_installer(1)), Version(0, 1, 94), None);
    u.wait("ready", |s| *s == UpdateState::Ready);
    u.core.act(Action::CheckForUpdate);
    u.wait("found", |s| matches!(s, UpdateState::Available(_)));
    u.core.act(Action::InstallUpdate);
    let s = u.wait("failed", |s| matches!(s, UpdateState::Failed { .. }));
    let UpdateState::Failed { version, reason } = s else {
        unreachable!()
    };
    assert_eq!(version, "0.1.95");
    assert!(reason.contains("error: could not compile"), "{reason}");
    assert!(reason.contains("update.log"), "{reason}");
    let said = u.texts();
    assert!(
        said.iter()
            .any(|t| t.starts_with("The update to 0.1.95 didn't install.")),
        "{said:?}"
    );
    let home = u.dir.path().join("home");
    let log = std::fs::read_to_string(home.join("logs").join("update.log")).unwrap();
    assert!(log.contains("Compiling graviola"), "{log}");
    assert!(!home.join("update.json").exists());
    assert_eq!(u.leftovers(), Vec::<PathBuf>::new());
}

#[test]
fn an_install_that_leaves_this_copy_running_asks_for_a_reopen() {
    let server = TestServer::start();
    offer(&server, "0.1.95");
    let u = Updating::start(&server, Ok(fake_installer(0)), Version(0, 1, 94), None);
    u.wait("ready", |s| *s == UpdateState::Ready);
    u.core.act(Action::CheckForUpdate);
    u.wait("found", |s| matches!(s, UpdateState::Available(_)));
    u.core.act(Action::InstallUpdate);
    u.wait("installed", |s| {
        *s == UpdateState::Installed("0.1.95".into())
    });
    let reopen = "Project Transfer 0.1.95 is installed. Quit and reopen it to use the new version.";
    assert!(u.texts().contains(&reopen.to_string()), "{:?}", u.texts());
    assert_eq!(u.leftovers(), Vec::<PathBuf>::new());
}

#[test]
fn a_finished_update_is_reported_and_cleared() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("scratch").join("pt-update-0123456789ab");
    std::fs::create_dir_all(folder.join("target")).unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let marker = Marker {
        version: "0.1.95".into(),
        from: "0.1.94".into(),
        folder: folder.clone(),
        // No process has this id.
        pid: u32::MAX,
        started_ms: crate::transfer::projects::now_ms(),
    };
    write_marker(&home, &marker).unwrap();
    let server = TestServer::start();
    let u = Updating::start_in(dir, &server, Ok(fake_installer(0)), Version(0, 1, 95), None);
    u.wait("ready", |s| *s == UpdateState::Ready);
    let end = Instant::now() + Duration::from_secs(20);
    while folder.exists() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!folder.exists());
    assert!(!home.join("update.json").exists());
    let updated = "Updated Project Transfer to 0.1.95.".to_string();
    assert!(u.texts().contains(&updated), "{:?}", u.texts());
}

/// A start after this copy began an update, whose installer this test
/// process stands in for: it outlives the test.
fn reopened(server: &TestServer, started_ms: i64) -> (Updating, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let folder = dir.path().join("scratch").join("pt-update-ba9876543210");
    std::fs::create_dir_all(&folder).unwrap();
    let marker = Marker {
        version: "0.1.95".into(),
        from: "0.1.94".into(),
        folder: folder.clone(),
        pid: std::process::id(),
        started_ms,
    };
    write_marker(&home, &marker).unwrap();
    let (me, first) = (Version(0, 1, 94), Some(Duration::ZERO));
    let u = Updating::start_in(dir, server, Ok(fake_installer(0)), me, first);
    (u, folder)
}

#[test]
fn an_update_still_building_is_shown_after_a_reopen() {
    let server = TestServer::start();
    let (u, folder) = reopened(&server, crate::transfer::projects::now_ms());
    u.wait("updating", |s| {
        matches!(s, UpdateState::Updating { version, step: UpdateStep::Building, .. } if version == "0.1.95")
    });
    std::thread::sleep(Duration::from_millis(200));
    assert!(folder.exists(), "a running build keeps its folder");
    assert_eq!(server.hits(), 0, "no check while it runs");
}

#[test]
fn a_reopened_update_is_given_up_after_the_longest_run() {
    // Begun just under the limit ago, by a process that lives on past it,
    // as one that took over a reused process id would.
    let server = TestServer::start();
    let limit = crate::update::run::LONGEST_RUN.as_millis() as i64;
    let started = crate::transfer::projects::now_ms() - limit + 1_500;
    let (u, folder) = reopened(&server, started);
    let s = u.wait("given up", |s| matches!(s, UpdateState::Failed { .. }));
    let UpdateState::Failed { version, reason } = s else {
        unreachable!()
    };
    assert_eq!(version, "0.1.95");
    assert!(reason.contains("two hours"), "{reason}");
    assert!(!folder.exists());
    assert!(!u.dir.path().join("home").join("update.json").exists());
}

#[test]
fn a_build_that_fails_stops_before_the_installer() {
    let server = TestServer::start();
    offer(&server, "0.1.95");
    let u = Updating::start(&server, Ok(fake_broken_build()), Version(0, 1, 94), None);
    u.wait("ready", |s| *s == UpdateState::Ready);
    u.core.act(Action::CheckForUpdate);
    u.wait("found", |s| matches!(s, UpdateState::Available(_)));
    u.core.act(Action::InstallUpdate);
    let s = u.wait("failed", |s| matches!(s, UpdateState::Failed { .. }));
    let UpdateState::Failed { reason, .. } = s else {
        unreachable!()
    };
    assert!(reason.contains("could not compile `xtask`"), "{reason}");
    let home = u.dir.path().join("home");
    let log = std::fs::read_to_string(home.join("logs").join("update.log")).unwrap();
    assert!(!log.contains("installing anyway"), "{log}");
    assert!(!home.join("update.json").exists());
    assert_eq!(u.leftovers(), Vec::<PathBuf>::new());
}
