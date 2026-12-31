//! What the command line can ask for besides the window: what is installed,
//! a backup of how projects are set up, or a restore of one, and what this
//! computer has to build with. The app runs itself for the last one
//! (`core::launch`).

use anyhow::{Context, bail};
use std::io::Write;
use std::path::{Path, PathBuf};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Does and says what `args`, the arguments after the program's name, ask
/// for, and returns the code to end with. None opens the window. Any other
/// argument opens it too, as before these options existed, so a launcher's
/// extras never stop the app.
pub fn run(args: &[String], data_home: Option<&Path>) -> Option<i32> {
    let done = answer(args, data_home)?;
    crate::terminal::attach();
    // A reader that has gone, such as `head`, is no reason to panic.
    Some(match done {
        Ok(said) => {
            let _ = writeln!(std::io::stdout(), "{said}");
            0
        }
        Err(e) => {
            let _ = writeln!(std::io::stderr(), "{e:#}");
            1
        }
    })
}

fn answer(args: &[String], data_home: Option<&Path>) -> Option<anyhow::Result<String>> {
    let (first, rest) = args.split_first()?;
    let asks_help = |arg: &String| matches!(arg.as_str(), "--help" | "-h");
    Some(match first.as_str() {
        "--version" | "-V" => Ok(format!("Project Transfer {VERSION}")),
        "--help" | "-h" => Ok(help(data_home)),
        "backup" | "restore" | "environment" if rest.iter().any(asks_help) => Ok(help(data_home)),
        "backup" => backup(rest, data_home),
        "restore" => restore(rest, data_home),
        "environment" => environment(rest),
        _ => return None,
    })
}

fn environment(args: &[String]) -> anyhow::Result<String> {
    if let Some(arg) = args.first() {
        bail!("There is nothing to say after environment, such as {arg}. See --help.");
    }
    let here = std::env::current_dir().ok();
    Ok(crate::environment::print(here.as_deref()))
}

fn backup(args: &[String], data_home: Option<&Path>) -> anyhow::Result<String> {
    let (file, settings) = read(args, &[])?;
    crate::backup::save(ready(data_home)?, file.as_deref(), settings)
}

fn restore(args: &[String], data_home: Option<&Path>) -> anyhow::Result<String> {
    // Versions before 1.0.175 asked for `--confirm`. The configuration that
    // a restore replaces is kept, so it can be undone.
    let (file, settings) = read(args, &["--confirm"])?;
    let file = file.context("Name the backup to restore, as in: restore backup.json")?;
    crate::backup::restore(ready(data_home)?, &file, settings)
}

/// The file that `args` name, and whether global settings go along.
fn read(args: &[String], ignored: &[&str]) -> anyhow::Result<(Option<PathBuf>, bool)> {
    let (mut file, mut settings) = (None, true);
    for arg in args {
        match arg.as_str() {
            "--skip-settings" => settings = false,
            arg if ignored.contains(&arg) => {}
            arg if arg.starts_with('-') => bail!("There is no option {arg}. See --help."),
            arg if file.is_none() => file = Some(PathBuf::from(arg)),
            arg => bail!(
                "One file at a time: {arg} is a second one. Put quotes around a name with spaces."
            ),
        }
    }
    Ok((file, settings))
}

fn ready(data_home: Option<&Path>) -> anyhow::Result<&Path> {
    crate::agent_start::check()?;
    data_home.context("Could not work out the data folder. Set PROJECT_TRANSFER_HOME.")
}

/// What to type in a terminal to back up with the program at `exe`: in
/// PowerShell on Windows, which waits only for a program made for a window
/// whose output goes on to somewhere.
pub fn typed_backup(exe: &Path) -> String {
    let path = exe.to_string_lossy();
    if cfg!(windows) {
        return format!("& '{}' backup | Out-Host", path.replace('\'', "''"));
    }
    let on_path = std::env::var_os("PATH").is_some_and(|all| {
        std::env::split_paths(&all).any(|dir| Some(dir.as_path()) == exe.parent())
    });
    match exe.file_name() {
        Some(name) if on_path => format!("{} backup", name.to_string_lossy()),
        _ => format!("'{}' backup", path.replace('\'', r"'\''")),
    }
}

fn help(data_home: Option<&Path>) -> String {
    let home = data_home.map_or("unknown".to_string(), |h| h.display().to_string());
    format!(
        "Project Transfer {VERSION}
Mirrors project folders between computers on the local network.

Usage:
  project-transfer                 Open the window
  project-transfer backup [FILE]   Save how all projects are set up
  project-transfer restore FILE    Go back to a backup
  project-transfer environment     List this computer's system and tools

A backup is one JSON file with the projects, their commands, the groups,
shared secrets and settings, and none of the files in the projects. Saved
values and secrets are plain text in it, so keep it private. Without FILE,
it is named by the day in the current folder.

A restore replaces all of that and keeps a copy of what it replaced. If
Project Transfer is open, a restore closes it, and its scratchpad notes go
as when you quit it. A backup leaves it open.

Options:
  --skip-settings  Leave global settings out of a backup or a restore
  -h, --help       Print this help
  -V, --version    Print the version

Environment:
  PROJECT_TRANSFER_HOME  The data folder, now {home}
  RUST_LOG               How much to log, such as info or debug. The log is
                         in the data folder's logs folder."
    )
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;
