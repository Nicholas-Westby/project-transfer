//! Starting the process of a command here: its script in this computer's
//! shell, or for Environment this app's own program. That says what a
//! command would find, as it is started like one, and ends with Stop.

use super::Core;
use crate::chain::runs_in;
use crate::commands::{self, Running, Sink};
use crate::model::{Command, Project};
use crate::remote_commands::runs_app;
use anyhow::Context;
use std::path::{Path, PathBuf};

impl Core {
    /// Runs `c` in `cwd` with the values in `env`. With `local`, whoever
    /// started it can answer what it asks.
    pub(super) fn launch(
        &self,
        c: &Command,
        cwd: &Path,
        env: &[(String, String)],
        out: impl Sink,
        local: bool,
    ) -> anyhow::Result<Running> {
        if !runs_app(c) {
            return commands::run_with_input(&c.line, cwd, env, out, local);
        }
        let program = self.program.as_ref();
        let program = program.context("this copy of Project Transfer can't find its program")?;
        commands::run_app(program, crate::remote_commands::ENVIRONMENT, cwd, out)
    }
}

/// Where `c`, a command of `p`, runs: in the project's primary folder, if
/// it has a place here. Environment only tells which volume that is on, so
/// it runs without one too.
pub(super) fn folder_for(p: &Project, c: &Command) -> Option<PathBuf> {
    let own = runs_in(p).map(PathBuf::from);
    if !runs_app(c) {
        return own;
    }
    Some(for_environment(own))
}

/// Where Environment runs for a project whose primary folder is `own`: in
/// it, or in the home folder where there is none. A process can't start in a
/// folder that is gone.
pub(super) fn for_environment(own: Option<PathBuf>) -> PathBuf {
    let there = own.filter(|folder| folder.is_dir());
    there.unwrap_or_else(|| std::env::home_dir().unwrap_or_else(std::env::temp_dir))
}
