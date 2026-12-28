//! Only local, configured folders can be opened from the window.
use super::Core;
use crate::model::{FolderId, Os, ProjectId};
use anyhow::{Context, ensure};
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

/// What shows a folder: the system's file manager, or nothing for a copy
/// of the app without a window, such as one a test starts. Such a copy
/// keeps the command it would have run, so that no test opens a window on
/// the desktop of whoever runs it, and a test can still read the command.
pub(super) enum Shower {
    System,
    Told(Mutex<Vec<String>>),
}

impl Shower {
    pub(super) fn new(window: bool) -> Shower {
        match window {
            true => Shower::System,
            false => Shower::Told(Mutex::default()),
        }
    }

    /// The commands kept since this was last asked, each told once.
    pub(super) fn take(&self) -> Vec<String> {
        match self {
            Shower::System => Vec::new(),
            Shower::Told(told) => std::mem::take(&mut *super::lock(told)),
        }
    }

    fn show(&self, dir: &Path, reveal: bool) -> anyhow::Result<()> {
        ensure!(
            dir.is_absolute() && dir.is_dir(),
            "Cannot find the folder {}. Check its location and try again.",
            dir.display()
        );
        let mut cmd = opener(Os::current(), dir, reveal);
        let told = match self {
            Shower::System => return start(&mut cmd, dir),
            Shower::Told(told) => told,
        };
        let mut line = vec![cmd.get_program().to_string_lossy()];
        line.extend(cmd.get_args().map(|a| a.to_string_lossy()));
        super::lock(told).push(line.join(" "));
        Ok(())
    }
}

impl super::AppCore {
    /// The file manager commands this copy would have run, which a copy
    /// without a window keeps in place of running them.
    pub fn shown(&self) -> Vec<String> {
        self.core.folders.take()
    }
}

impl Core {
    pub(super) fn open_log_folder(&self) -> anyhow::Result<()> {
        let logs = std::path::absolute(self.shared.store.logs_dir())?;
        self.folders.show(&logs, false)
    }

    /// Shows where the files are that came with the note `id`.
    pub(super) fn show_note_files(&self, id: uuid::Uuid) -> anyhow::Result<()> {
        let kept = {
            let s = self.ui.lock();
            let note = s.scratchpad.iter().find(|e| e.id == id);
            note.and_then(|e| e.files.iter().find_map(|f| f.kept.clone()))
        };
        let kept = kept.context("The note's files are gone.")?;
        self.folders.show(&std::path::absolute(&kept.path)?, false)
    }

    pub(super) async fn reveal_folder(
        &self,
        project: ProjectId,
        folder: FolderId,
    ) -> anyhow::Result<()> {
        let dir = self
            .shared
            .projects
            .read()
            .await
            .iter()
            .find(|p| p.id == project)
            .and_then(|p| p.folders.iter().find(|f| f.id == folder))
            .and_then(|f| f.local_path.clone())
            .context("Choose a folder on this computer first.")?;
        let folders = self.folders.clone();
        tokio::task::spawn_blocking(move || folders.show(&dir, true)).await?
    }
}

/// Explorer's one argument for `dir`. Explorer reads its own command
/// line, where a comma or an equals sign ends a path that is not in
/// quotes, and Rust quotes an argument only for a space. No Windows path
/// holds a quote.
fn explorer_arg(dir: &Path, reveal: bool) -> OsString {
    let mut arg = OsString::from(if reveal { "/select,\"" } else { "\"" });
    arg.push(dir);
    arg.push("\"");
    arg
}

/// What shows `dir`: selected in the folder it is in, with `reveal` and
/// where the file manager can.
fn opener(os: Os, dir: &Path, reveal: bool) -> Command {
    let mut cmd = Command::new(match os {
        Os::MacOs => "open",
        Os::Windows => "explorer",
        // Linux desktops answer to xdg-open; `open` there is another
        // program, if there is one at all.
        Os::Linux => "xdg-open",
    });
    match os {
        Os::Windows => {
            let arg = explorer_arg(dir, reveal);
            #[cfg(windows)]
            std::os::windows::process::CommandExt::raw_arg(&mut cmd, arg);
            // Only a test asks another system for Explorer's command.
            #[cfg(not(windows))]
            cmd.arg(arg);
        }
        Os::MacOs if reveal => {
            cmd.arg("-R").arg(dir);
        }
        // On Linux the desktop chooses its file manager, which opens the
        // folder itself.
        Os::MacOs | Os::Linux => {
            cmd.arg(dir);
        }
    }
    cmd
}

fn start(cmd: &mut Command, dir: &Path) -> anyhow::Result<()> {
    let mut child = cmd
        .spawn()
        .with_context(|| format!("Could not open {}. Check your file manager.", dir.display()))?;
    // Reaped off the runtime so the opener never lingers as a zombie.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn selection_is_only_for_projects_and_only_where_supported() {
        let dir = Path::new("/Users/jdoe/Dev/seed catalog");
        let args = |os, reveal| -> Vec<OsString> {
            let cmd = opener(os, dir, reveal);
            cmd.get_args().map(OsStr::to_owned).collect()
        };
        assert_eq!(opener(Os::MacOs, dir, true).get_program(), "open");
        assert_eq!(args(Os::MacOs, true), ["-R".as_ref(), dir.as_os_str()]);
        assert_eq!(args(Os::MacOs, false), [dir.as_os_str()]);
        assert_eq!(opener(Os::Linux, dir, true).get_program(), "xdg-open");
        assert_eq!(args(Os::Linux, true), [dir.as_os_str()]);
        assert_eq!(opener(Os::Windows, dir, true).get_program(), "explorer");
        assert_eq!(args(Os::Windows, true).len(), 1);
    }

    #[test]
    fn explorer_gets_its_path_in_quotes() {
        // Unquoted, Explorer ends the path at the comma or the equals
        // sign and opens another folder.
        let dir = Path::new(r"C:\Dev\comma,test\eq=semi;x");
        assert_eq!(
            explorer_arg(dir, true),
            r#"/select,"C:\Dev\comma,test\eq=semi;x""#
        );
        assert_eq!(explorer_arg(dir, false), r#""C:\Dev\comma,test\eq=semi;x""#);
        let cmd = opener(Os::Windows, dir, true);
        assert!(cmd.get_args().eq([explorer_arg(dir, true).as_os_str()]));
    }

    #[test]
    fn a_copy_without_a_window_starts_nothing_and_keeps_the_command() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Shower::new(false);
        kept.show(dir.path(), true).unwrap();
        kept.show(dir.path(), false).unwrap();
        let told = kept.take();
        let program = opener(Os::current(), dir.path(), true);
        let program = program.get_program().to_string_lossy();
        assert_eq!(told.len(), 2, "{told:?}");
        for line in &told {
            assert!(line.starts_with(&*program), "{line}");
            assert!(line.contains(&*dir.path().to_string_lossy()), "{line}");
        }
        assert!(kept.take().is_empty(), "each is told once");
        // A folder that is gone is still an error, and no command.
        assert!(kept.show(&dir.path().join("gone"), true).is_err());
        assert!(kept.take().is_empty());
        assert!(Shower::new(true).take().is_empty());
    }
}
