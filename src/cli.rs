//! What the command line can ask for besides the window, so people and
//! scripts can check what is installed without opening it.

use std::path::Path;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The text to print for `args`, the arguments after the program's name, or
/// None to open the window. Any other argument opens the window too, as
/// before these options existed, so a launcher's extras never stop the app.
pub fn answer(args: &[String], data_home: Option<&Path>) -> Option<String> {
    match args.first().map(String::as_str)? {
        "--version" | "-V" => Some(format!("Project Transfer {VERSION}\n")),
        "--help" | "-h" => Some(help(data_home)),
        _ => None,
    }
}

pub fn configuration(args: &[String]) -> bool {
    matches!(args.first().map(String::as_str), Some("backup" | "restore"))
}

pub fn run(store: &crate::store::Store, args: &[String]) -> anyhow::Result<String> {
    use crate::backup::Operation;
    let operation = match args.first().map(String::as_str) {
        Some("backup") => Operation::Backup,
        Some("restore") => Operation::Restore,
        _ => anyhow::bail!("Choose backup or restore."),
    };
    let mut settings = true;
    let mut confirm = false;
    let mut path = None;
    for arg in &args[1..] {
        match arg.as_str() {
            "--skip-settings" => settings = false,
            "--confirm" if operation == Operation::Restore => confirm = true,
            arg if !arg.starts_with('-') && path.is_none() => path = Some(Path::new(arg)),
            _ => anyhow::bail!("Unexpected argument {arg}. See project-transfer --help."),
        }
    }
    let path = path.ok_or_else(|| {
        anyhow::anyhow!("Supply a backup file path. See project-transfer --help.")
    })?;
    anyhow::ensure!(
        operation == Operation::Backup || confirm,
        "Restore replaces all project configuration and commands. Add --confirm to proceed."
    );
    crate::backup::offline(store, operation, path, settings)
}

fn help(data_home: Option<&Path>) -> String {
    let home = data_home.map_or("unknown".to_string(), |h| h.display().to_string());
    format!(
        "Project Transfer {VERSION}
Mirrors project folders between computers on the local network.

Usage: project-transfer [--help | --version]
       project-transfer backup FILE [--skip-settings]
       project-transfer restore FILE --confirm [--skip-settings]

Close the app first. Backup saves all project configuration, commands and
global settings in a new JSON file. Restore replaces the configuration
from a trusted backup. Use --skip-settings to leave out global settings.
Project files, identity and pairings stay on this computer.

With no options it opens the window. Only one copy runs per data folder;
opening it again brings that copy's window forward.

Options:
  -h, --help     Print this help and exit
  -V, --version  Print the version and exit

Environment:
  PROJECT_TRANSFER_HOME  The data folder, now {home}
  RUST_LOG               How much to log, such as info or debug. The log is
                         in the data folder's logs folder.
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_version_is_the_crates() {
        let want = format!("Project Transfer {}\n", env!("CARGO_PKG_VERSION"));
        for flag in ["--version", "-V"] {
            assert_eq!(answer(&args(&[flag]), None).as_deref(), Some(&*want));
        }
    }

    #[test]
    fn help_names_the_data_folder_in_use() {
        let text = answer(&args(&["--help"]), Some(Path::new("/data/pt"))).unwrap();
        assert!(text.contains("PROJECT_TRANSFER_HOME  The data folder, now /data/pt"));
        assert!(text.contains("Usage: project-transfer"), "{text}");
        assert_eq!(answer(&args(&["-h"]), None), Some(help(None)));
    }

    #[test]
    fn anything_else_opens_the_window() {
        for a in [&[][..], &["--bogus"], &["/some/file"]] {
            assert_eq!(answer(&args(a), None), None, "{a:?}");
        }
    }
}
