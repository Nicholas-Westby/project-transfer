//! The login shell of this computer's user, which runs a command's script
//! on macOS and Linux, as a terminal would.
//!
//! It reads its user's profile first, or programs that are installed for
//! that user alone wouldn't be found. What the profile sets would then hide
//! a shared secret of the same name, so the script begins by setting the
//! secret again.

use std::ffi::OsStr;
#[cfg(unix)]
use std::ffi::OsString;
use std::path::Path;

/// What carries a shared secret past the profile, with a number behind it.
const CARRIER: &str = "PROJECT_TRANSFER_SECRET_";

#[cfg(unix)]
pub(super) fn command(line: &str, env: &[(String, String)]) -> std::process::Command {
    in_shell(&login_shell(), line, env)
}

/// This app's own program at `program`, in place of the shell once that has
/// read the profile.
#[cfg(unix)]
pub(super) fn app(program: &Path, asks: &str) -> anyhow::Result<std::process::Command> {
    let Some(program) = program.to_str() else {
        anyhow::bail!("the folder that Project Transfer is in has a name that is no text");
    };
    Ok(command(&by_name(program, asks), &[]))
}

/// The line that has a shell start `program`, whatever its path holds.
fn by_name(program: &str, asks: &str) -> String {
    format!("exec '{}' {asks}", program.replace('\'', r"'\''"))
}

#[cfg(unix)]
fn in_shell(shell: &OsStr, line: &str, env: &[(String, String)]) -> std::process::Command {
    use std::os::unix::process::CommandExt;
    let (first, carried) = over_profile(shell, env);
    let mut c = std::process::Command::new(shell);
    match file_name(shell) {
        // They know -l only by itself. A hyphen before the name says the same.
        name @ ("csh" | "tcsh") => c.arg0(format!("-{name}")).arg("-c"),
        _ => c.arg("-lc"),
    };
    c.arg(first + line).envs(carried);
    c
}

fn file_name(shell: &OsStr) -> &str {
    let name = Path::new(shell).file_name().and_then(OsStr::to_str);
    name.unwrap_or_default()
}

/// What a script in `shell` begins with, on its own first line, and the
/// variables that this reads. A profile knows nothing of the names that are
/// this app's own, and in a shell that isn't known here it wins.
fn over_profile(shell: &OsStr, env: &[(String, String)]) -> (String, Vec<(String, String)>) {
    let fish = match file_name(shell) {
        "fish" => true,
        "sh" | "bash" | "zsh" | "dash" | "ksh" => false,
        _ => return Default::default(),
    };
    // Names become code here, so only plain ones.
    let plain = |var: &str| var.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let secrets = env
        .iter()
        .filter(|(var, _)| !super::apps_own(var) && plain(var));
    let mut first = String::new();
    let mut carried = Vec::new();
    for (n, (var, value)) in secrets.enumerate() {
        let from = format!("{CARRIER}{n}");
        first += &match fish {
            true => format!("set -gx {var} \"${from}\"; set -e {from}; "),
            false => format!("export {var}=\"${from}\"; unset {from}; "),
        };
        carried.push((from, value.clone()));
    }
    (first, carried)
}

/// A desktop session sets `$SHELL`; an app started some other way may not
/// have it, so the user's entry in the user database comes next.
#[cfg(unix)]
pub(crate) fn login_shell() -> OsString {
    let env = std::env::var_os("SHELL");
    choose_shell(env, passwd_shell)
}

/// `/bin/sh` last: every unix system has it, unlike zsh, which stock Ubuntu
/// lacks.
#[cfg(unix)]
fn choose_shell(env: Option<OsString>, passwd: impl FnOnce() -> Option<OsString>) -> OsString {
    env.filter(|s| !s.is_empty())
        .or_else(passwd)
        .unwrap_or_else(|| "/bin/sh".into())
}

/// The login shell the user database names for this user.
#[cfg(unix)]
fn passwd_shell() -> Option<OsString> {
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
        return (!shell.is_empty()).then(|| OsStr::from_bytes(shell).to_owned());
    }
}

#[cfg(test)]
#[path = "commands_shell_tests.rs"]
mod tests;
