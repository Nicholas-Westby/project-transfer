//! Has a program say its version, for no longer than there is time.
//! Nothing here installs or fetches anything.

use super::begin;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// How a program answered.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// What it printed, its errors last: some say their version there.
    Said(String),
    /// It is there, but not in time.
    Late,
    /// It is there and failed.
    Failed,
    /// There is none, or only what stands in for one.
    None,
}

/// What keeps a tool from fetching another version of itself, looking for
/// a newer one, or greeting whoever runs it first.
const QUIET: [(&str, &str); 17] = [
    // It would write a version into the `package.json` of the home folder.
    ("COREPACK_ENABLE_AUTO_PIN", "0"),
    ("COREPACK_ENABLE_DOWNLOAD_PROMPT", "0"),
    ("COREPACK_ENABLE_NETWORK", "0"),
    ("DENO_NO_UPDATE_CHECK", "1"),
    ("DOTNET_CLI_TELEMETRY_OPTOUT", "1"),
    ("DOTNET_NOLOGO", "1"),
    ("DOTNET_SKIP_FIRST_TIME_EXPERIENCE", "1"),
    ("GH_NO_UPDATE_NOTIFIER", "1"),
    // It would make up a name for this computer and keep it.
    ("GH_TELEMETRY", "0"),
    ("GOTOOLCHAIN", "local"),
    ("NO_UPDATE_NOTIFIER", "1"),
    // pnpm fetches the version that a `package.json` over it names: up to
    // version 10 by the first of these, and since then by the second.
    ("npm_config_manage_package_manager_versions", "false"),
    ("pnpm_config_pm_on_fail", "ignore"),
    ("POWERSHELL_TELEMETRY_OPTOUT", "1"),
    ("POWERSHELL_UPDATECHECK", "Off"),
    // Python's install manager installs one where there is none.
    ("PYTHON_MANAGER_AUTOMATIC_INSTALL", "false"),
    ("RUSTUP_AUTO_INSTALL", "0"),
];

/// Options for each run of Java and of Node, and so of npm. A version is the
/// same without them, and with them a tool can wait for a debugger or load a
/// file. Java also says them first, where one can look like its version.
const OPTIONS: [&str; 4] = [
    "JAVA_TOOL_OPTIONS",
    "JDK_JAVA_OPTIONS",
    "NODE_OPTIONS",
    "_JAVA_OPTIONS",
];

/// Runs `program` with `args` from the home folder, and gives it until `by`.
pub fn ask(program: &Path, args: &[&str], by: Instant) -> Answer {
    #[cfg(target_os = "macos")]
    let Some(program) = &super::macos_tools::itself(program, by) else {
        return Answer::None;
    };
    // Without a home folder that is there, no program would start.
    let home = std::env::home_dir().filter(|f| f.is_dir());
    let mut command = Command::new(program);
    quiet(&mut command)
        .args(args)
        .current_dir(home.unwrap_or_else(std::env::temp_dir))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(path) = super::on_path::for_a_tool() {
        command.env("PATH", path);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    match command.spawn() {
        Ok(child) => answer(child, by),
        Err(_) if program.exists() => Answer::Failed,
        Err(_) => Answer::None,
    }
}

/// Has `command` say its version and do nothing else.
fn quiet(command: &mut Command) -> &mut Command {
    for options in OPTIONS {
        command.env_remove(options);
    }
    command.envs(QUIET)
}

fn answer(mut child: Child, by: Instant) -> Answer {
    // What it started itself, as npm does on Windows, would keep the pipes
    // open after it was ended: so they are read apart, and left be then.
    let (tell, told) = channel();
    let (out, err) = (child.stdout.take(), child.stderr.take());
    read(0, out, tell.clone());
    read(1, err, tell);
    let mut said = [String::new(), String::new()];
    loop {
        match told.recv_timeout(by.saturating_duration_since(Instant::now())) {
            Ok((which, text)) => said[which] = text,
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => return ended(child),
        }
    }
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= by => return ended(child),
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(_) => return Answer::Failed,
        }
    };
    match status.code() {
        Some(0) => Answer::Said(said.concat()),
        Some(NOT_THERE) => Answer::None,
        _ => Answer::Failed,
    }
}

/// What a program that only stands in for another one ends with where that
/// isn't installed: the one Windows has for Python, or a version manager's.
const NOT_THERE: i32 = if cfg!(windows) { 9009 } else { 127 };

/// Ends one that is late, with what it started. On Windows that ends with
/// this program (`windows::leave_nothing`).
fn ended(mut child: Child) -> Answer {
    #[cfg(unix)]
    super::descendants::end(child.id());
    let _ = child.kill();
    let _ = child.wait();
    Answer::Late
}

fn read(
    which: usize,
    from: Option<impl Read + Send + 'static>,
    tell: std::sync::mpsc::Sender<(usize, String)>,
) {
    /// More than any of them has to say.
    const MOST: u64 = 64 * 1024;
    let Some(from) = from else { return };
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = from.take(MOST).read_to_end(&mut bytes);
        let mut text = String::from_utf8_lossy(&bytes).into_owned();
        text.push('\n');
        let _ = tell.send((which, text));
    });
}

/// What `each` gives for every one of `all`, asked at once. None for one
/// that broke down, and for one that hangs until `then`: a disk can keep
/// whoever looks into it, and nothing ends that.
pub fn at_once<T: Send + 'static, R: Send + 'static>(
    all: impl IntoIterator<Item = T>,
    then: Instant,
    each: impl Fn(T) -> R + Clone + Send + 'static,
) -> Vec<Option<R>> {
    let ask = |one| {
        let each = each.clone();
        begin(move || each(one))
    };
    let asked: Vec<_> = all.into_iter().map(ask).collect();
    asked.into_iter().map(|one| one.until(then)).collect()
}

#[cfg(test)]
#[path = "ask_tests.rs"]
mod tests;
