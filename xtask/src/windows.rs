//! Windows installer: copies the binary and adds a Start menu shortcut.

use crate::{build_release, open_again, run};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
mod icons;
#[cfg(windows)]
mod running;

const EXE_NAME: &str = "Project Transfer.exe";

pub fn default_destination(local_app_data: &Path) -> PathBuf {
    local_app_data.join("Programs").join("Project Transfer")
}

/// A second install or an update must leave a shortcut to a working
/// copy alone. An unreadable shortcut may be one too.
pub fn shortcut_script(lnk: &Path, target: &Path) -> String {
    let q = |p: &Path| ps_quote(&p.to_string_lossy());
    format!(
        r#"$ErrorActionPreference = 'Stop'
$link = '{link}'
$target = '{target}'
$shell = New-Object -ComObject WScript.Shell
if (Test-Path -LiteralPath $link) {{
    try {{
        $was = $shell.CreateShortcut($link).TargetPath
        if (!$was -or ($was -ne $target -and (Test-Path -LiteralPath $was))) {{
            Write-Host 'Keeping the existing Start menu shortcut.' $was
            exit 0
        }}
    }} catch {{
        Write-Host 'Could not check the Start menu shortcut. Leaving it unchanged.'
        exit 0
    }}
}}
$s = $shell.CreateShortcut($link)
$s.TargetPath = $target
$s.WorkingDirectory = '{folder}'
$s.Save()"#,
        link = q(lnk),
        target = q(target),
        folder = q(target.parent().unwrap_or(Path::new(".")))
    )
}

/// Escapes text for a single-quoted PowerShell string. PowerShell also ends
/// such a string at the typographic single quotes, so those are doubled too.
fn ps_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            out.push(c);
        }
        out.push(c);
    }
    out
}

/// Old copy aside, new copy in, old copy deleted. On failure the old copy is
/// put back.
fn swap_in(staged: &Path, target: &Path, old: &Path) -> Result<()> {
    if old.exists() {
        if target.exists() {
            let _ = std::fs::remove_file(old);
        } else {
            // A run that died between the two renames left `.old` as the
            // only copy of the app.
            std::fs::rename(old, target).context("could not restore the previous copy")?;
        }
    }
    let had_old = target.exists();
    if had_old {
        std::fs::rename(target, old).context("could not move the old copy aside")?;
    }
    if let Err(e) = std::fs::rename(staged, target) {
        if had_old {
            let _ = std::fs::rename(old, target);
        }
        bail!("could not move the new copy into place: {e}");
    }
    let _ = std::fs::remove_file(old);
    Ok(())
}

pub fn install(root: &Path, dest: Option<PathBuf>, reopen: bool) -> Result<()> {
    let dest = match dest {
        Some(d) => d,
        None => default_destination(&PathBuf::from(
            std::env::var("LOCALAPPDATA").context("LOCALAPPDATA is not set")?,
        )),
    };
    let dest = std::path::absolute(dest)?;
    let exe = build_release(root)?;
    std::fs::create_dir_all(&dest)?;

    // Stage beside the target so the final rename stays on one volume.
    let staged = dest.join("Project Transfer.exe.new");
    let target = dest.join(EXE_NAME);
    let old = dest.join("Project Transfer.exe.old");
    std::fs::copy(&exe, &staged).context("could not copy the new build")?;

    #[cfg(windows)]
    let closed = running::stop_running(&target);
    #[cfg(not(windows))]
    let closed = false;
    let swapped = swap_in(&staged, &target, &old);
    // After a failed swap too, which put the old copy back.
    if reopen && closed {
        open_again(&target);
    }
    swapped?;

    let appdata = PathBuf::from(std::env::var("APPDATA").context("APPDATA is not set")?);
    let programs = appdata.join(r"Microsoft\Windows\Start Menu\Programs");
    let lnk = programs.join("Project Transfer.lnk");
    #[cfg(windows)]
    icons::refresh(&appdata, &target, &lnk);
    run(Command::new("powershell").args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        &shortcut_script(&lnk, &target),
    ]))?;
    println!("{}", target.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destination_is_under_programs() {
        let d = default_destination(Path::new("C:/Users/me/AppData/Local"));
        assert!(d.ends_with("Programs/Project Transfer"));
    }

    fn file(dir: &Path, name: &str, body: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, body).unwrap();
        p
    }

    #[test]
    fn swap_replaces_and_clears_a_stale_old_copy() {
        let dir = tempfile::tempdir().unwrap();
        let staged = file(dir.path(), "a.new", "new");
        let target = file(dir.path(), "a.exe", "current");
        let old = file(dir.path(), "a.old", "stale");
        swap_in(&staged, &target, &old).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "new");
        assert!(!old.exists() && !staged.exists());
    }

    #[test]
    fn swap_keeps_the_only_copy_left_by_an_interrupted_run() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("a.exe");
        let old = file(dir.path(), "a.old", "previous");
        // A missing staged file makes the final rename fail.
        let err = swap_in(&dir.path().join("a.new"), &target, &old);
        assert!(err.is_err());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "previous");
    }

    #[test]
    fn shortcut_script_quotes_paths() {
        let s = shortcut_script(
            Path::new("C:/a/It's.lnk"),
            Path::new("C:/p/Project Transfer.exe"),
        );
        assert!(s.contains("It''s.lnk"));
        assert!(s.contains("$target = 'C:/p/Project Transfer.exe'"));
        assert!(s.contains("$s.TargetPath = $target"));
    }

    #[cfg(windows)]
    #[test]
    fn a_second_install_keeps_a_working_shortcut_and_repairs_a_broken_one() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("Test's shortcut.lnk");
        let first = file(dir.path(), "first.exe", "first");
        let second = file(dir.path(), "second.exe", "second");
        let install = |target: &Path, expected: &Path| {
            let check = format!(
                "$s = (New-Object -ComObject WScript.Shell).CreateShortcut('{}'); \
                 if ($s.TargetPath -ne '{}') {{ throw $s.TargetPath }}",
                ps_quote(&link.to_string_lossy()),
                ps_quote(&expected.to_string_lossy())
            );
            for script in [shortcut_script(&link, target), check] {
                run(Command::new("powershell").args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    &script,
                ]))
                .unwrap();
            }
        };
        install(&first, &first);
        install(&second, &first);
        std::fs::remove_file(first).unwrap();
        install(&second, &second);
    }

    #[test]
    fn typographic_quotes_are_doubled_too() {
        let s = shortcut_script(
            Path::new("C:/Users/Jane\u{2019}s/a\u{2018}b\u{201A}c\u{201B}d.lnk"),
            Path::new("C:/p/x.exe"),
        );
        assert!(
            s.contains(
                "Jane\u{2019}\u{2019}s/a\u{2018}\u{2018}b\u{201A}\u{201A}c\u{201B}\u{201B}d.lnk"
            ),
            "{s}"
        );
    }
}
