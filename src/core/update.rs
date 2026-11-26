//! Updating this copy: the core's side of `crate::update`. Every step
//! blocks (asking GitHub, unpacking, the installer), so each runs off the
//! runtime's workers, and `UiState::update` says where it is.

use super::{Core, lock};
use crate::transfer::projects::now_ms;

use crate::update::{Installer, Setup, UpdateOptions, Version, fetch, setup};

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tracing::{info, warn};

/// What the window shows about updating this copy.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum UpdateState {
    /// This copy doesn't update itself: it runs from its source folder.
    #[default]
    Off,
    /// It can't on this computer; the reason says what to do.
    Unable(String),
    /// Ready to look.
    Ready,
    Checking,
    /// Nothing newer, as of then.
    Latest {
        at_ms: i64,
    },
    /// This newer version is on offer.
    Available(String),
    /// The last look failed, and why.
    CheckFailed(String),
    Updating {
        version: String,
        step: UpdateStep,
        /// What the installer said last.
        detail: String,
    },
    /// The update stopped, and why; this version still runs.
    Failed {
        version: String,
        reason: String,
    },
    /// Installed, but this copy kept running, so it needs reopening.
    Installed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateStep {
    Downloading,
    Building,
}

pub(super) struct Updater {
    pub(super) opts: UpdateOptions,
    /// The data home, where `update.json` goes.
    pub(super) home: PathBuf,
    pub(super) log: PathBuf,
    /// What installs an update here, or why nothing can, once known.
    setup: Mutex<Option<Result<Installer, String>>>,
    /// The newest version the activity strip has named, so it is said once.
    announced: Mutex<Option<Version>>,
}

impl Updater {
    pub(super) fn new(opts: UpdateOptions, home: PathBuf, logs: PathBuf) -> Updater {
        Updater {
            opts,
            home,
            log: logs.join("update.log"),
            setup: Mutex::new(None),
            announced: Mutex::new(None),
        }
    }
}

impl Core {
    /// Takes up what an earlier update left, learns whether this copy can
    /// update here, then looks for a newer version after a pause.
    pub(super) async fn start_updates(self) {
        let Some(u) = self.updates.clone() else {
            return;
        };
        // First, so the state it finds isn't overwritten by what follows.
        let (core, earlier) = (self.clone(), u.clone());
        let _ = tokio::task::spawn_blocking(move || core.resume_update(&earlier)).await;
        let given = u.clone();
        let found = tokio::task::spawn_blocking(move || match &given.opts.setup {
            Setup::ThisComputer => setup::this_computer(),
            Setup::Given(result) => result.clone(),
        })
        .await
        .unwrap_or_else(|e| {
            Err(format!(
                "Project Transfer can't tell whether it can update itself ({e})."
            ))
        });
        match &found {
            Ok(i) => info!(
                "updates: installs build with {} {:?}, then run {} {:?}",
                i.build.program.display(),
                i.build.args,
                i.install.program.display(),
                i.install.args
            ),
            Err(why) => info!("updates: off on this computer: {why}"),
        }
        let next = match &found {
            Ok(_) => UpdateState::Ready,
            Err(why) => UpdateState::Unable(why.clone()),
        };
        let able = found.is_ok();
        *lock(&u.setup) = Some(found);
        self.ui.update(|s| {
            if s.update == UpdateState::Off {
                s.update = next;
            }
        });
        if let (true, Some(wait)) = (able, u.opts.first_check) {
            tokio::time::sleep(wait).await;
            self.check(&u);
        }
    }

    pub(super) fn check_for_update(&self) {
        if let Some(u) = self.updates.clone() {
            self.check(&u);
        }
    }

    fn check(&self, u: &Arc<Updater>) {
        let started = self.ui.update(|s| {
            let free = matches!(
                s.update,
                UpdateState::Ready
                    | UpdateState::Latest { .. }
                    | UpdateState::Available(_)
                    | UpdateState::CheckFailed(_)
                    | UpdateState::Failed { .. }
            );
            if free {
                s.update = UpdateState::Checking;
            }
            free
        });
        if !started {
            return;
        }
        let (core, u) = (self.clone(), u.clone());
        tokio::task::spawn_blocking(move || {
            let me = u.opts.version;
            let next = match fetch::latest(&u.opts.source) {
                Ok(v) if v > me => {
                    info!(
                        "updates: {} offers {v}; this is {me}",
                        u.opts.source.manifest
                    );
                    if lock(&u.announced).replace(v) != Some(v) {
                        core.ui.info(format!(
                            "Project Transfer {v} is available. This computer has {me}."
                        ));
                    }
                    UpdateState::Available(v.to_string())
                }
                Ok(v) => {
                    info!(
                        "updates: {} offers {v}; this is {me}",
                        u.opts.source.manifest
                    );
                    UpdateState::Latest { at_ms: now_ms() }
                }
                Err(e) => {
                    // Settings says so; being offline is no news for the
                    // activity strip.
                    warn!("updates: could not check: {e:#}");
                    UpdateState::CheckFailed(sentence(&e))
                }
            };
            core.ui.update(|s| {
                if s.update == UpdateState::Checking {
                    s.update = next;
                }
            });
        });
    }

    pub(super) fn install_update(&self) {
        let Some(u) = self.updates.clone() else {
            return;
        };
        let installer = match lock(&u.setup).clone() {
            Some(Ok(i)) => i,
            Some(Err(why)) => return self.ui.update(|s| s.update = UpdateState::Unable(why)),
            None => return,
        };
        let version = self.ui.update(|s| {
            let v = match &s.update {
                UpdateState::Available(v) | UpdateState::Failed { version: v, .. } => v.clone(),
                _ => return None,
            };
            let detail = String::new();
            let step = UpdateStep::Downloading;
            s.update = UpdateState::Updating {
                version: v.clone(),
                step,
                detail,
            };
            Some(v)
        });
        let Some(version) = version else {
            return;
        };
        self.ui.info(format!(
            "Updating Project Transfer to {version}. It closes and opens again once the new \
             version is built."
        ));
        let core = self.clone();
        tokio::task::spawn_blocking(move || core.run_update(&u, &installer, &version));
    }
}

/// An error as a sentence for the window.
pub(super) fn sentence(e: &anyhow::Error) -> String {
    let text = format!("{e:#}");
    match text.ends_with(['.', '!', '?']) {
        true => text,
        false => format!("{text}."),
    }
}
