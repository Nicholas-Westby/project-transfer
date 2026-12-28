//! Installing an update, and taking up one an earlier copy started. The
//! installer closes this copy once it has built the new one, so most of
//! what is here ends with the process; `update.json` carries the rest to
//! the copy the installer opens.

use super::Core;
use super::update::{UpdateState, UpdateStep, Updater, sentence};
use crate::transfer::projects::now_ms;
use crate::update::run::{self, Marker, Resume};
use crate::update::{Installer, Step, fetch};
use std::ffi::OsStr;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::time::Duration;
use tracing::{info, warn};

/// How long a new copy waits for the installer that opened it to exit
/// before removing its folder: Windows can't remove a running program.
const INSTALLER_EXIT: Duration = Duration::from_secs(120);
/// How often the installer's latest line is read.
const WATCH: Duration = Duration::from_secs(1);
/// Enough of the end of update.log for its last lines.
const TAIL: u64 = 16 * 1024;

impl Core {
    pub(super) fn run_update(&self, u: &Updater, installer: &Installer, offered: &str) {
        // First, as what an earlier one left may be the room this one needs.
        run::sweep(&u.opts.scratch, run::ABANDONED);
        let folder = match run::new_folder(&u.opts.scratch) {
            Ok(f) => f,
            Err(e) => {
                let scratch = u.opts.scratch.display();
                return self.update_failed(
                    offered,
                    format!(
                        "Could not make a folder for the download in {scratch} ({e}). Check \
                         that the disk has room, then try again."
                    ),
                );
            }
        };
        let outcome = self.build_in(u, installer, offered, &folder);
        // The installer has exited, and left this copy running.
        run::clear_marker(&u.home);
        run::remove_folder(&folder, None, Duration::ZERO);
        match outcome {
            Ok(v) => {
                self.ui
                    .update(|s| s.update = UpdateState::Installed(v.clone()));
                self.ui.warn(format!(
                    "Project Transfer {v} is installed. Quit and reopen it to use the new version."
                ));
            }
            Err((v, reason)) => self.update_failed(&v, reason),
        }
    }

    /// Downloads into `folder` and runs the installer there until it exits.
    /// Usually it closes this copy first, and this never returns.
    fn build_in(
        &self,
        u: &Updater,
        installer: &Installer,
        offered: &str,
        folder: &Path,
    ) -> Result<String, (String, String)> {
        info!(
            "updates: downloading {} into {}",
            u.opts.source.archive,
            folder.display()
        );
        let version =
            fetch::download(&u.opts.source, folder).map_err(|e| (offered.into(), sentence(&e)))?;
        if version <= u.opts.version {
            let why = format!("The download is version {version}, no newer than this copy.");
            return Err((offered.into(), why));
        }
        let v = version.to_string();
        self.ui.update(|s| {
            s.update = UpdateState::Updating {
                version: v.clone(),
                step: UpdateStep::Building,
                detail: String::new(),
            }
        });
        // Each update's log starts empty, and both steps add to it.
        if let Err(e) = std::fs::File::create(&u.log) {
            warn!("updates: could not empty {}: {e}", u.log.display());
        }
        let path = installer.path.as_deref();
        let run = |step: &Step, advice: &str| {
            self.run_step(u, step, path, folder, &v, advice)
                .map_err(|why| (v.clone(), why))
        };
        // cargo only builds the installer, which then runs on its own: the
        // app it reopens must descend from neither cargo nor rustup.
        run(
            &installer.build,
            "Check that Rust is installed, then try again.",
        )?;
        run(&installer.install, LOG)?;
        info!("updates: the installer ended without closing this copy");
        Ok(v.clone())
    }

    /// Runs one step to its end, with `update.json` naming it, so that the
    /// next start can clean up after a copy the installer closed or that
    /// was quit meanwhile.
    fn run_step(
        &self,
        u: &Updater,
        step: &Step,
        path: Option<&OsStr>,
        folder: &Path,
        version: &str,
        advice: &str,
    ) -> Result<(), String> {
        let program = step.program.display();
        let (args, f, log) = (&step.args, folder.display(), u.log.display());
        info!("updates: running {program} {args:?} in {f}, output in {log}");
        let mut child = run::start(step, path, folder, &u.log)
            .map_err(|e| format!("Could not start {program} ({e}). {advice}"))?;
        let marker = Marker {
            version: version.into(),
            from: u.opts.version.to_string(),
            folder: folder.to_path_buf(),
            pid: child.id(),
            started_ms: now_ms(),
        };
        if let Err(e) = run::write_marker(&u.home, &marker) {
            warn!("updates: could not save update.json, so the next start can't remove {f}: {e:#}");
        }
        let status = self.watch(&u.log, || child.try_wait());
        info!("updates: {program} ended ({status:?})");
        match status {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(stopped(&u.log, &s.to_string())),
            Err(e) => Err(format!("Lost track of the installer ({e}). {LOG}")),
        }
    }

    /// Shows the installer's latest line until `ended` says it is done.
    fn watch<T>(
        &self,
        log: &Path,
        mut ended: impl FnMut() -> io::Result<Option<T>>,
    ) -> io::Result<T> {
        loop {
            if let Some(done) = ended()? {
                return Ok(done);
            }
            let line = tail(log)
                .as_deref()
                .and_then(run::last_line)
                .unwrap_or_default();
            let stale = matches!(&self.ui.lock().update, UpdateState::Updating { detail, .. } if *detail != line);
            if stale {
                self.ui.update(|s| {
                    if let UpdateState::Updating { detail, .. } = &mut s.update {
                        *detail = line;
                    }
                });
            }
            std::thread::sleep(WATCH);
        }
    }

    /// Reads `update.json`, left by the update that closed the last copy.
    pub(super) fn resume_update(&self, u: &Updater) {
        let scratch = u.opts.scratch.clone();
        spawn("update-sweep", move || run::sweep(&scratch, run::ABANDONED));
        let Some(m) = run::read_marker(&u.home) else {
            return;
        };
        let me = u.opts.version;
        let how = run::resume(&m, me, run::alive(m.pid), now_ms());
        info!(
            "updates: update.json says {} was installing over {}: {how:?}",
            m.version, m.from
        );
        match how {
            Resume::Updated => {
                self.ui.info(format!("Updated Project Transfer to {me}."));
                run::clear_marker(&u.home);
                // The installer that opened this copy may still be exiting.
                spawn("update-cleanup", move || {
                    run::remove_folder(&m.folder, Some(m.pid), INSTALLER_EXIT);
                });
            }
            Resume::Running => {
                self.ui.update(|s| {
                    s.update = UpdateState::Updating {
                        version: m.version.clone(),
                        step: UpdateStep::Building,
                        detail: String::new(),
                    }
                });
                let (core, log, home) = (self.clone(), u.log.clone(), u.home.clone());
                spawn("update-watch", move || {
                    // Past the limit, a pid still alive is taken to be some
                    // other program's, which may run for as long as it likes.
                    let over = || run::overdue(&m, now_ms());
                    let ended = || Ok((!run::alive(m.pid) || over()).then_some(()));
                    let _ = core.watch(&log, ended);
                    // Still here, so it closed nothing: it never installed.
                    let why = match over() {
                        true => format!("The installer didn't finish within two hours. {LOG}"),
                        false => stopped(&log, "it ended without installing"),
                    };
                    run::clear_marker(&home);
                    run::remove_folder(&m.folder, None, Duration::ZERO);
                    core.update_failed(&m.version, why);
                });
            }
            Resume::Failed => {
                run::clear_marker(&u.home);
                self.update_failed(&m.version, stopped(&u.log, "it ended without installing"));
                spawn("update-cleanup", move || {
                    run::remove_folder(&m.folder, None, Duration::ZERO);
                });
            }
        }
    }

    fn update_failed(&self, version: &str, reason: String) {
        let failed = UpdateState::Failed {
            version: version.to_string(),
            reason: reason.clone(),
        };
        self.ui.update(|s| s.update = failed);
        self.ui
            .error(format!("The update to {version} didn't install. {reason}"));
    }
}

const LOG: &str = "Its output is in update.log in the log folder.";

/// Why the installer stopped, from what it printed last.
fn stopped(log: &Path, how: &str) -> String {
    match tail(log).as_deref().and_then(run::failure_line) {
        Some(line) => format!("The installer stopped ({line}). {LOG}"),
        None => format!("The installer stopped ({how}). {LOG}"),
    }
}

/// The end of the installer's output, which grows a line per crate built.
fn tail(log: &Path) -> Option<String> {
    let mut file = std::fs::File::open(log).ok()?;
    let len = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(TAIL))).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(work) {
        warn!("updates: could not start {name}: {e}");
    }
}
