//! Project tooling: `cargo xtask install`, `icon`, `screenshot`, `tidy`,
//! `bump-version`, `words`, `pre-commit` and `hooks`.

mod addresses;
mod icon;
mod linux;
mod mac;
mod phrases;
mod processor;
mod screenshot;
mod tidy;
mod toolchain;
mod version;
mod windows;
mod word_list;
mod words;

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const USAGE: &str = "usage: cargo xtask <command>\n\n  install [--dest <folder>]   build the app and install it\n          [--all-users]       on Linux, for everyone, under /usr/local (as root)\n          [--reopen]          open the app again if the install closed it (updates do)\n  icon                        render assets/icon.png (and icon.ico)\n  screenshot                  render the README screenshot from mock data\n  tidy                        clear this project's replaced builds out of target/\n          [--all]             clear all of the app's builds, also those in use\n  tidy-reminder               what Claude Code's hook runs: says when target/ is big\n  bump-version                count the version up and stage it\n  words                       rewrite the word and phrase lists and stage them\n  pre-commit                  bump-version, then words (the pre-commit hook runs this)\n  hooks                       turn on the pre-commit hook for this clone";

#[derive(Debug, PartialEq)]
enum Task {
    Install {
        dest: Option<PathBuf>,
        all_users: bool,
        /// Opens the app again if the install closed it, as updates do.
        reopen: bool,
    },
    Icon,
    Screenshot,
    Tidy {
        /// Clears the builds in use too.
        all: bool,
    },
    TidyReminder,
    BumpVersion,
    Words,
    PreCommit,
    Hooks,
}

fn parse_args(args: &[String]) -> Result<Task> {
    match args.first().map(String::as_str) {
        Some("icon") if args.len() == 1 => Ok(Task::Icon),
        Some("screenshot") if args.len() == 1 => Ok(Task::Screenshot),
        Some("tidy") if args.len() == 1 => Ok(Task::Tidy { all: false }),
        Some("tidy") if args[1..] == ["--all"] => Ok(Task::Tidy { all: true }),
        Some("tidy-reminder") if args.len() == 1 => Ok(Task::TidyReminder),
        Some("bump-version") if args.len() == 1 => Ok(Task::BumpVersion),
        Some("words") if args.len() == 1 => Ok(Task::Words),
        Some("pre-commit") if args.len() == 1 => Ok(Task::PreCommit),
        Some("hooks") if args.len() == 1 => Ok(Task::Hooks),
        Some("install") => {
            let (mut dest, mut all_users, mut reopen) = (None, false, false);
            let mut rest = args[1..].iter();
            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "--dest" => {
                        let value = rest.next().context("--dest needs a folder")?;
                        dest = Some(PathBuf::from(value));
                    }
                    "--all-users" => all_users = true,
                    "--reopen" => reopen = true,
                    other => bail!("unknown option {other}\n{USAGE}"),
                }
            }
            Ok(Task::Install {
                dest,
                all_users,
                reopen,
            })
        }
        _ => bail!("{USAGE}"),
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args)? {
        Task::Icon => icon::render_files(&repo_root()),
        Task::Screenshot => screenshot::render(&repo_root()),
        Task::Tidy { all } => tidy::run(&repo_root(), all),
        Task::TidyReminder => {
            tidy::reminder::run(&repo_root().join("target"));
            Ok(())
        }
        Task::BumpVersion => bump_version(),
        Task::Words => refresh_words(),
        Task::PreCommit => bump_version().and_then(|()| refresh_words()),
        Task::Hooks => {
            version::install_hooks(&repo_root())?;
            println!(
                "Every commit in this clone now counts the version up and refreshes the word and phrase lists."
            );
            Ok(())
        }
        Task::Install {
            dest,
            all_users,
            reopen,
        } => {
            processor::check()?;
            // Resolve now: the installer changes nothing about the working
            // directory, but a relative path should mean the caller's.
            let dest = dest.map(|d| std::path::absolute(&d)).transpose()?;
            if cfg!(target_os = "linux") {
                return linux::install(&repo_root(), dest, all_users, reopen);
            }
            if all_users {
                bail!(
                    "--all-users is for Linux; elsewhere the installer already puts the app where every user finds it, or pass --dest"
                );
            }
            if cfg!(target_os = "macos") {
                mac::install(&repo_root(), dest, reopen)
            } else if cfg!(windows) {
                windows::install(&repo_root(), dest, reopen)
            } else {
                bail!("the installer supports macOS, Windows and Linux only")
            }
        }
    }
}

fn bump_version() -> Result<()> {
    let v = version::bump(&repo_root())?;
    println!("Version {v}");
    Ok(())
}

fn refresh_words() -> Result<()> {
    let counts = word_list::refresh(&repo_root())?;
    let (added, removed) = counts.words;
    println!("Words since the last push: {added} added, {removed} removed");
    let (added, removed) = counts.phrases;
    println!("Phrases since the last push: {added} added, {removed} removed");
    Ok(())
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives inside the workspace")
        .to_path_buf()
}

/// Builds the release binary and returns its path. It is marked as an
/// installed copy, the only kind that updates itself (`src/update`).
fn build_release(root: &Path) -> Result<PathBuf> {
    run(toolchain::cargo()
        .command(root)
        .env("PROJECT_TRANSFER_INSTALLED", "1")
        .args(["build", "--release", "--package", "project-transfer"]))?;
    let exe = if cfg!(windows) {
        "project-transfer.exe"
    } else {
        "project-transfer"
    };
    let path = target_dir(root)?.join("release").join(exe);
    if !path.is_file() {
        bail!("the build finished but {} is missing", path.display());
    }
    Ok(path)
}

fn target_dir(root: &Path) -> Result<PathBuf> {
    let meta = metadata(root)?;
    Ok(PathBuf::from(
        meta["target_directory"]
            .as_str()
            .context("cargo metadata has no target_directory")?,
    ))
}

fn metadata(root: &Path) -> Result<serde_json::Value> {
    let out = toolchain::cargo()
        .command(root)
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .output()
        .context("could not run cargo metadata")?;
    if !out.status.success() {
        bail!("cargo metadata failed");
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

/// The app crate's version from Cargo.toml.
fn app_version(root: &Path) -> Result<String> {
    let meta = metadata(root)?;
    meta["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == "project-transfer")
        .and_then(|p| p["version"].as_str())
        .map(str::to_owned)
        .context("project-transfer is not in the workspace")
}

/// Whether this user can make things in `dir`, found by trying.
fn writable_dir(dir: &Path) -> bool {
    let probe = dir.join(format!(".write-test-{}", std::process::id()));
    let ok = std::fs::create_dir(&probe).is_ok();
    let _ = std::fs::remove_dir(&probe);
    ok
}

/// Starts the program at `exe` again after the install closed it for an
/// update (macOS goes through `open` instead). It runs on its own, in its
/// own folder, so the update's download can be removed while it runs.
fn open_again(exe: &Path) {
    let mut cmd = Command::new(exe);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    #[cfg(windows)]
    {
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        let flags = DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP;
        std::os::windows::process::CommandExt::creation_flags(&mut cmd, flags);
    }
    match cmd.spawn() {
        Ok(_) => println!("Opened {}", exe.display()),
        Err(e) => eprintln!(
            "Could not open {} again ({e}). Open it yourself.",
            exe.display()
        ),
    }
}

/// Runs a command, failing with its name when it exits non-zero.
fn run(cmd: &mut Command) -> Result<()> {
    let name = format!("{:?}", cmd.get_program());
    let status = cmd
        .status()
        .with_context(|| format!("could not start {name}"))?;
    if !status.success() {
        bail!("{name} failed ({status})");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_commands() {
        assert_eq!(parse_args(&args(&["icon"])).unwrap(), Task::Icon);
        assert_eq!(
            parse_args(&args(&["screenshot"])).unwrap(),
            Task::Screenshot
        );
        assert_eq!(
            parse_args(&args(&["bump-version"])).unwrap(),
            Task::BumpVersion
        );
        for (given, all) in [(&["tidy"][..], false), (&["tidy", "--all"], true)] {
            assert_eq!(parse_args(&args(given)).unwrap(), Task::Tidy { all });
        }
        assert_eq!(parse_args(&args(&["hooks"])).unwrap(), Task::Hooks);
        assert_eq!(parse_args(&args(&["words"])).unwrap(), Task::Words);
        assert_eq!(parse_args(&args(&["pre-commit"])).unwrap(), Task::PreCommit);
        assert_eq!(
            parse_args(&args(&["install"])).unwrap(),
            Task::Install {
                dest: None,
                all_users: false,
                reopen: false
            }
        );
        assert_eq!(
            parse_args(&args(&["install", "--dest", "/x"])).unwrap(),
            Task::Install {
                dest: Some("/x".into()),
                all_users: false,
                reopen: false
            }
        );
        assert_eq!(
            parse_args(&args(&["install", "--all-users"])).unwrap(),
            Task::Install {
                dest: None,
                all_users: true,
                reopen: false
            }
        );
    }

    #[test]
    fn parses_install_for_an_update() {
        assert_eq!(
            parse_args(&args(&["install", "--reopen"])).unwrap(),
            Task::Install {
                dest: None,
                all_users: false,
                reopen: true
            }
        );
        // What a copy that updates itself runs.
        assert_eq!(
            parse_args(&args(&["install", "--dest", "/x", "--reopen"])).unwrap(),
            Task::Install {
                dest: Some("/x".into()),
                all_users: false,
                reopen: true
            }
        );
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse_args(&args(&[])).is_err());
        assert!(parse_args(&args(&["install", "--dest"])).is_err());
        assert!(parse_args(&args(&["install", "--bogus"])).is_err());
        assert!(parse_args(&args(&["nope"])).is_err());
        assert!(parse_args(&args(&["screenshot", "x"])).is_err());
        assert!(parse_args(&args(&["tidy", "--al"])).is_err());
        assert!(parse_args(&args(&["tidy", "--all", "x"])).is_err());
    }
}
