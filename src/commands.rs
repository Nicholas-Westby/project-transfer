//! Runs a project's commands on this computer and streams their output.
use crate::model::Command;
use anyhow::Context;
use pieces::pump;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, SyncSender};

/// The longest piece of output handed on as one line. A line that never
/// ends would otherwise be held whole, however much the command prints.
pub const MAX_LINE: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub enum CommandOutput {
    /// A line, or a piece of one too long to hand on whole. `open` when
    /// no line end followed the text: the line goes on in the next piece,
    /// or the output ended without one.
    Line {
        stderr: bool,
        text: String,
        open: bool,
    },
    /// What a chain of commands is at now. No command says this.
    At(String),
    /// None when the process was ended by a signal, for example by Stop.
    Exited(Option<i32>),
    Failed(String),
}

/// Where a command's output goes.
pub trait Sink: Clone + Send + 'static {
    /// False once nobody reads it any more.
    fn put(&self, out: CommandOutput) -> bool;
}

impl Sink for Sender<CommandOutput> {
    fn put(&self, out: CommandOutput) -> bool {
        self.send(out).is_ok()
    }
}

/// Holds the command back while its reader falls behind: it waits to
/// print, as it would at a full pipe, and nothing piles up here.
impl Sink for SyncSender<CommandOutput> {
    fn put(&self, out: CommandOutput) -> bool {
        self.send(out).is_ok()
    }
}

#[path = "commands_interactive.rs"]
mod interactive;
#[cfg(windows)]
#[path = "commands_job.rs"]
mod job;
#[path = "commands_pieces.rs"]
mod pieces;
pub use interactive::Replies;

pub struct Running {
    pub(crate) input: Option<Replies>,
    /// Unix stops the command's process group by its id.
    #[cfg(unix)]
    pid: u32,
    /// Windows stops every process in the command's job.
    #[cfg(windows)]
    job: job::Job,
    // Guards against signalling a recycled pid after the command has exited.
    done: Arc<AtomicBool>,
}

impl Running {
    pub fn stop(&self) {
        if self.done.load(Ordering::SeqCst) {
            return;
        }
        #[cfg(unix)]
        // The command runs in its own process group, so this also reaches
        // anything the shell started (a `sleep`, a dev server).
        // SAFETY: kill(2) takes plain integers and touches no Rust memory. The
        // negative pid targets the group we created; `done` is only set once
        // every group member has closed its pipes, so the pgid cannot have
        // been recycled.
        unsafe {
            libc::kill(-(self.pid as i32), libc::SIGKILL);
        }
        #[cfg(windows)]
        // Ends the shell and everything it started, so their pipes close and
        // the reader threads finish.
        self.job.terminate();
    }
}

pub fn command_hash(cmd: &Command) -> String {
    Sha256::digest(cmd.line.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// True for commands that never ran here or whose text changed since they did.
pub fn needs_confirmation(cmd: &Command) -> bool {
    cmd.last_run_hash.as_deref() != Some(command_hash(cmd).as_str())
}

/// Whether the user must see and confirm the text before it runs: new or
/// changed here, or written for another system.
pub fn must_confirm(cmd: &Command) -> bool {
    needs_confirmation(cmd) || cmd.created_on != crate::model::Os::current()
}

#[cfg(not(windows))]
fn shell_command(line: &str) -> std::process::Command {
    let mut c = std::process::Command::new(login_shell());
    c.arg("-lc").arg(line);
    c
}

/// A desktop session sets `$SHELL`; an app started some other way may not
/// have it, so the user's entry in the user database comes next.
#[cfg(unix)]
fn login_shell() -> std::ffi::OsString {
    let env = std::env::var_os("SHELL");
    choose_shell(env, passwd_shell)
}

/// `/bin/sh` last: every unix system has it, unlike zsh, which stock Ubuntu
/// lacks.
#[cfg(unix)]
fn choose_shell(
    env: Option<std::ffi::OsString>,
    passwd: impl FnOnce() -> Option<std::ffi::OsString>,
) -> std::ffi::OsString {
    env.filter(|s| !s.is_empty())
        .or_else(passwd)
        .unwrap_or_else(|| "/bin/sh".into())
}

/// The login shell the user database names for this user.
#[cfg(unix)]
fn passwd_shell() -> Option<std::ffi::OsString> {
    use std::os::unix::ffi::OsStrExt;
    // The reentrant call, since commands start from several threads.
    let mut len = 1024;
    loop {
        let mut buf = vec![0 as libc::c_char; len];
        // SAFETY: an all-zero passwd is valid (null pointers, zero ids), and
        // getpwuid_r only fills it with pointers into `buf`.
        let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
        let mut found = std::ptr::null_mut();
        // SAFETY: every pointer is to memory this frame owns, `len` is the
        // buffer's real size, and getuid can't fail.
        let rc = unsafe {
            libc::getpwuid_r(libc::getuid(), &mut pwd, buf.as_mut_ptr(), len, &mut found)
        };
        if rc == libc::ERANGE && len < 1 << 20 {
            len *= 4;
            continue;
        }
        if rc != 0 || found.is_null() || pwd.pw_shell.is_null() {
            return None;
        }
        // SAFETY: on success pw_shell points at a NUL-terminated string in
        // `buf`, which is still alive here.
        let shell = unsafe { std::ffi::CStr::from_ptr(pwd.pw_shell) }.to_bytes();
        return (!shell.is_empty()).then(|| std::ffi::OsStr::from_bytes(shell).to_owned());
    }
}

#[cfg(windows)]
fn shell_command(line: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut c = std::process::Command::new("powershell");
    c.args(["-NoProfile", "-Command", line]);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

/// PowerShell reads an environment variable as `$env:INPUT_X`; a plain
/// variable of the same name lets `$INPUT_X` work there as it does in sh.
#[cfg(any(windows, test))]
fn powershell_line(line: &str, env: &[(String, String)]) -> String {
    // Names become code here, so only plain ones; inputs never have others.
    let plain = |v: &&String| v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let mut script: String = env
        .iter()
        .map(|(var, _)| var)
        .filter(plain)
        // Lines of their own, so the command's first line still starts one,
        // as a `#Requires` must.
        .map(|var| format!("${var} = $env:{var}\n"))
        .collect();
    script.push_str(line);
    script
}

/// Errors (missing folder, shell cannot start) are only returned, never sent on
/// `out`; `CommandOutput::Failed` is for failures after the command started.
/// `env` holds the values of the command's inputs.
pub fn run(
    line: &str,
    cwd: &Path,
    env: &[(String, String)],
    out: impl Sink,
) -> anyhow::Result<Running> {
    run_with_input(line, cwd, env, out, false)
}

pub(crate) fn run_with_input(
    line: &str,
    cwd: &Path,
    env: &[(String, String)],
    out: impl Sink,
    local: bool,
) -> anyhow::Result<Running> {
    if !cwd.is_dir() {
        anyhow::bail!(
            "The primary folder {} does not exist on this computer.",
            cwd.display()
        );
    }
    #[cfg(not(windows))]
    let mut shell = shell_command(line);
    #[cfg(windows)]
    let job = job::Job::new().context("could not set up the command's job object")?;
    #[cfg(windows)]
    let mut shell = if local {
        shell_command(&powershell_line(interactive::POWERSHELL, env))
    } else {
        shell_command(&powershell_line(line, env))
    };
    shell
        .envs(env.iter().map(|(var, value)| (var, value)))
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    let terminal = if local {
        Some(interactive::terminal(&mut shell).context("could not open a terminal for input")?)
    } else {
        std::os::unix::process::CommandExt::process_group(&mut shell, 0);
        None
    };
    #[cfg(unix)]
    let input = terminal
        .as_ref()
        .map(|f| f.try_clone().map(Replies::new))
        .transpose()?;
    #[cfg(windows)]
    if local {
        // Parse the saved text on its own. A leading using or param
        // statement must still be the first statement in the script.
        shell
            .env("PROJECT_TRANSFER_SCRIPT", line)
            .stdin(Stdio::piped());
    }
    let mut child = shell.spawn().context("could not start the shell")?;
    drop(shell);
    #[cfg(windows)]
    let input = child.stdin.take().map(Replies::new);
    #[cfg(windows)]
    if let Err(e) = job.assign(&child) {
        let _ = child.kill();
        return Err(e).context("could not put the command in a job object");
    }
    #[cfg(unix)]
    let pid = child.id();
    let readers = [
        #[cfg(unix)]
        terminal.map(|s| interactive::pump(s, false, out.clone())),
        child
            .stdout
            .take()
            .map(|s| pump(s, false, out.clone(), local)),
        child
            .stderr
            .take()
            .map(|s| pump(s, true, out.clone(), local)),
    ];
    let done = Arc::new(AtomicBool::new(false));
    let d = done.clone();
    std::thread::spawn(move || {
        let status = child.wait().map_err(|e| e.to_string());
        // Drain output first so the exit code is always the last event. Group
        // members (`sleep 30 &`) can hold the pipes after the shell exits, and
        // Stop must keep working until they are gone.
        for r in readers.into_iter().flatten() {
            let _ = r.join();
        }
        d.store(true, Ordering::SeqCst);
        out.put(match status {
            Ok(s) => CommandOutput::Exited(s.code()),
            Err(e) => CommandOutput::Failed(e),
        });
    });
    Ok(Running {
        input,
        #[cfg(unix)]
        pid,
        #[cfg(windows)]
        job,
        done,
    })
}

#[cfg(test)]
#[path = "commands_output_tests.rs"]
mod output_tests;
#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
