//! A separate, short-lived input channel per local process. A reply from
//! an old frame can never reach the next step or another run of a script.
use super::{CommandOutput, Sink, pieces};
use std::io::{Read, Write};
#[cfg(unix)]
use std::process::Command;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::{self, JoinHandle};

#[derive(Clone, Debug)]
pub struct Replies {
    pub id: uuid::Uuid,
    sender: SyncSender<Option<String>>,
}

impl PartialEq for Replies {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Replies {
    /// The writer may block on a full pipe. The window never waits for it.
    pub fn new(mut to: impl Write + Send + 'static) -> Self {
        let (sender, rx) = sync_channel::<Option<String>>(4);
        thread::spawn(move || {
            for reply in rx {
                let Some(text) = reply else {
                    // The terminal stays open to drain any final output.
                    #[cfg(unix)]
                    let _ = to.write_all(&[4]);
                    break;
                };
                if writeln!(to, "{text}").and_then(|_| to.flush()).is_err() {
                    break;
                }
            }
        });
        Self {
            id: uuid::Uuid::new_v4(),
            sender,
        }
    }

    pub fn send(&self, line: Option<String>) -> Result<(), &'static str> {
        if let Some(s) = &line
            && (s.len() > 4096 || s.chars().any(char::is_control))
        {
            return Err("Send one line of up to 4 KiB without control characters.");
        }
        self.sender.try_send(line).map_err(|e| match e {
            std::sync::mpsc::TrySendError::Full(_) => {
                "The command is still reading. Try again shortly."
            }
            _ => "The command has stopped accepting input.",
        })
    }
}

/// Prompts often have no newline. Forward each read right away, holding
/// back only the bytes that might end partway through a character or CRLF.
pub(super) fn pump(
    mut from: impl Read + Send + 'static,
    stderr: bool,
    out: impl Sink,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut buf = [0; 8192];
        let mut held = 0;
        loop {
            let n = match from.read(&mut buf[held..]) {
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Ok(n) => n,
                Err(_) => 0,
            };
            let end = held + n;
            held = 0;
            for part in buf[..end].split_inclusive(|b| *b == b'\n') {
                let open = !part.ends_with(b"\n");
                let line = if open {
                    held = if n == 0 { 0 } else { pieces::unsettled(part) };
                    &part[..part.len() - held]
                } else {
                    let text = &part[..part.len() - 1];
                    text.strip_suffix(b"\r").unwrap_or(text)
                };
                if open && line.is_empty() {
                    continue;
                }
                let text = String::from_utf8_lossy(line).into_owned();
                if !out.put(CommandOutput::Line { stderr, text, open }) {
                    return;
                }
            }
            if n == 0 {
                break;
            }
            buf.copy_within(end - held..end, 0);
        }
    })
}

/// With redirected stdin, Windows PowerShell 5.1 swallows Read-Host's
/// prompt and echoes even a masked reply to stdout. Give the local session
/// a line reader that owns neither the window nor the console. The user's
/// script and all answers stay separate, including inside a called .ps1.
#[cfg(windows)]
pub(super) const POWERSHELL: &str = r#"
[Console]::SetIn([IO.StreamReader]::new([Console]::OpenStandardInput(), [Text.Encoding]::UTF8))
$projectTransferOut = [IO.StreamWriter]::new([Console]::OpenStandardOutput(), [Text.UTF8Encoding]::new($false))
$projectTransferOut.AutoFlush = $true
[Console]::SetOut($projectTransferOut)
function Read-Host {
    [CmdletBinding()]
    param(
        [Parameter(Position=0, ValueFromRemainingArguments=$true)] [object[]] $Prompt,
        [switch] $AsSecureString,
        [switch] $MaskInput
    )
    if ($null -ne $Prompt) { [Console]::Write(($Prompt -join ' ') + ': ') }
    $answer = [Console]::ReadLine()
    [Console]::WriteLine()
    if ($null -eq $answer) { return }
    if (!$AsSecureString) { return $answer }
    $secret = [Security.SecureString]::new()
    foreach ($ch in $answer.ToCharArray()) { $secret.AppendChar($ch) }
    $secret.MakeReadOnly()
    return $secret
}
$projectTransferScript = [ScriptBlock]::Create($env:PROJECT_TRANSFER_SCRIPT)
$env:PROJECT_TRANSFER_SCRIPT = $null
. $projectTransferScript
"#;

#[cfg(unix)]
pub(super) fn terminal(shell: &mut Command) -> std::io::Result<std::fs::File> {
    use std::fs::File;
    use std::io::Error;
    use std::os::fd::FromRawFd;
    use std::os::unix::process::CommandExt;
    use std::ptr::null_mut;

    let mut master = -1;
    let mut slave = -1;
    // SAFETY: openpty writes two owned descriptors on success. All optional
    // buffers are null. The Files below close both descriptors on any error.
    let (master, slave) = unsafe {
        if libc::openpty(&mut master, &mut slave, null_mut(), null_mut(), null_mut()) < 0 {
            return Err(Error::last_os_error());
        }
        let files = (File::from_raw_fd(master), File::from_raw_fd(slave));
        for fd in [master, slave] {
            if libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) < 0 {
                return Err(Error::last_os_error());
            }
        }
        // Replies, including passwords, should never echo into output.
        let mut mode = std::mem::zeroed::<libc::termios>();
        if libc::tcgetattr(slave, &mut mode) < 0 {
            return Err(Error::last_os_error());
        }
        mode.c_lflag &= !(libc::ECHO | libc::ECHONL);
        mode.c_cc[libc::VEOF] = 4;
        if libc::tcsetattr(slave, libc::TCSANOW, &mode) < 0 {
            return Err(Error::last_os_error());
        }
        files
    };
    shell.stdin(slave);
    // SAFETY: only async-signal-safe calls in the child, after stdin has
    // been installed. setsid creates the group Stop targets and lets tools
    // that prompt via /dev/tty use this terminal.
    unsafe {
        shell.pre_exec(|| {
            if libc::setsid() == -1 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) == -1 {
                return Err(Error::last_os_error());
            }
            Ok(())
        });
    }
    Ok(master)
}

#[cfg(test)]
#[path = "commands_interactive_tests.rs"]
mod tests;
