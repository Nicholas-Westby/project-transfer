//! The shells there are, the one that runs a project's commands first.

#[cfg(unix)]
use super::ask::at_once;
#[cfg(windows)]
use super::on_path::on_path;
use super::tools::{Tool, said, versions};
use super::{Fact, fact, read};
use std::time::Instant;

/// What the line of the shell that runs commands is called.
const RUNS: &str = "Commands run in";

const fn shell(
    name: &'static str,
    asks: &'static [(&'static str, &'static [&'static str])],
) -> Tool {
    Tool {
        name,
        asks,
        read: read::version,
    }
}

const POWERSHELL: Tool = shell("PowerShell", &[("pwsh", &["--version"])]);

#[cfg(windows)]
pub fn all(by: Instant) -> Vec<Fact> {
    use super::registry::{Key, text};
    let engine = r"SOFTWARE\Microsoft\PowerShell\3\PowerShellEngine";
    let own = text(Key::Machine, engine, "PowerShellVersion");
    let own = format!("Windows PowerShell {}", own.unwrap_or_default());
    let mut all = vec![fact(RUNS, own.trim())];
    // Both at once: after one that is late the other would have no time.
    let bash = super::begin(move || said(&git_bash()?, &["--version"], read::version, by));
    let newer = versions(&[POWERSHELL], by).pop().flatten();
    all.extend(newer.map(|v| fact(POWERSHELL.name, v)));
    let bash = bash.until(by + super::LONGER / 2).flatten();
    all.extend(bash.map(|v| fact("Git Bash", v)));
    let linux = super::registry::texts(
        Key::User,
        r"Software\Microsoft\Windows\CurrentVersion\Lxss",
        "DistributionName",
    );
    if !linux.is_empty() {
        // As they are registered: asked itself, each would start.
        all.push(fact("Linux (WSL)", linux.join(", ")));
    }
    all
}

/// The bash that comes with Git, which has its own folder and is on few
/// computers' `PATH`.
#[cfg(windows)]
fn git_bash() -> Option<std::path::PathBuf> {
    let git = on_path("git").into_iter().next()?;
    let beside = |up: usize| Some(git.ancestors().nth(up)?.join(r"bin\bash.exe"));
    // `Git\cmd\git.exe`, or `Git\mingw64\bin\git.exe`.
    let known = [beside(2), beside(3)].into_iter().flatten();
    known.into_iter().find(|b| b.is_file())
}

#[cfg(unix)]
pub fn all(by: Instant) -> Vec<Fact> {
    use std::path::{Path, PathBuf};
    let name = |p: &Path| {
        let name = p.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    };
    let version = move |p: &PathBuf| match name(p).as_str() {
        // Others take the question for a script to run.
        "bash" | "zsh" | "fish" => said(p, &["--version"], read::version, by),
        _ => None,
    };
    let titled = move |p: PathBuf| match version(&p) {
        Some(v) => format!("{} {v}", name(&p)),
        None => name(&p),
    };
    // The one that runs commands first, and then one of each other name: a
    // system lists the same one in two folders.
    let mut there = vec![PathBuf::from(crate::commands::login_shell())];
    let listed = std::fs::read_to_string("/etc/shells").unwrap_or_default();
    for shell in listed.lines().filter(|l| l.starts_with('/')) {
        let shell = PathBuf::from(shell);
        let known = ["bash", "zsh", "fish", "dash", "ksh", "tcsh", "sh"];
        let seen = there.iter().any(|s| name(s) == name(&shell));
        if known.contains(&&*name(&shell)) && !seen && shell.exists() {
            there.push(shell);
        }
    }
    let newer = super::begin(move || versions(&[POWERSHELL], by).pop().flatten());
    let said = at_once(there.clone(), by + super::LONGER / 2, titled);
    let said = said.into_iter().zip(&there);
    let mut said = said.map(|(said, shell)| said.unwrap_or_else(|| name(shell)));
    let own = said.next().unwrap_or_default();
    let mut others: Vec<String> = said.collect();
    let newer = newer.until(by + super::LONGER / 2).flatten();
    others.extend(newer.map(|v| format!("{} {v}", POWERSHELL.name)));
    let mut all = vec![fact(RUNS, format!("{own}, as a login shell"))];
    if !others.is_empty() {
        all.push(fact("Also there", others.join(", ")));
    }
    all
}
