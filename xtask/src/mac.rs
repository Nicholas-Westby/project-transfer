//! macOS installer: builds Project Transfer.app and puts it in Applications.

use crate::{app_version, build_release, icon, run, writable_dir};
use anyhow::{Context, Result, bail};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// What an app opened again keeps from the copy the install closed: Launch
/// Services starts apps with none of the caller's environment.
const FORWARD: [&str; 2] = ["PROJECT_TRANSFER_HOME", "RUST_LOG"];

/// The arguments `open` takes to start a new copy of `app` with `env`.
pub fn open_args(app: &Path, env: &[(String, String)]) -> Vec<OsString> {
    let mut args = vec![OsString::from("-n")];
    for (name, value) in env {
        args.push("--env".into());
        args.push(format!("{name}={value}").into());
    }
    args.push(app.into());
    args
}

/// The `FORWARD` variables `get` finds set.
pub fn forwarded(get: impl Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    FORWARD
        .iter()
        .filter_map(|name| Some((name.to_string(), get(name)?)))
        .collect()
}

/// Opens the app again after the install closed it for an update.
fn open_again(app: &Path) {
    let env = forwarded(|name| std::env::var(name).ok());
    match run(Command::new("open").args(open_args(app, &env))) {
        Ok(()) => println!("Opened {}", app.display()),
        Err(e) => eprintln!(
            "Could not open {} again ({e:#}). Open it yourself.",
            app.display()
        ),
    }
}

const APP_NAME: &str = "Project Transfer.app";
const EXECUTABLE: &str = "project-transfer";
const LSREGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

/// Where the app goes: `--dest`, else /Applications when writable, else
/// ~/Applications.
pub fn choose_destination(dest: Option<PathBuf>, system_writable: bool, home: &Path) -> PathBuf {
    match dest {
        Some(d) => d,
        None if system_writable => PathBuf::from("/Applications"),
        None => home.join("Applications"),
    }
}

/// The iconset file names and pixel sizes iconutil expects.
pub fn iconset_entries() -> Vec<(String, u32)> {
    let mut entries = Vec::new();
    for base in [16u32, 32, 128, 256, 512] {
        entries.push((format!("icon_{base}x{base}.png"), base));
        entries.push((format!("icon_{base}x{base}@2x.png"), base * 2));
    }
    entries
}

/// Both version keys get the app version: it counts up with every commit,
/// so it serves as the build number too.
pub fn info_plist(version: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleIdentifier</key>
	<string>local.project-transfer</string>
	<key>CFBundleExecutable</key>
	<string>{EXECUTABLE}</string>
	<key>CFBundleName</key>
	<string>Project Transfer</string>
	<key>CFBundleDisplayName</key>
	<string>Project Transfer</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleIconFile</key>
	<string>AppIcon</string>
	<key>CFBundleShortVersionString</key>
	<string>{version}</string>
	<key>CFBundleVersion</key>
	<string>{version}</string>
	<key>LSMinimumSystemVersion</key>
	<string>12.0</string>
	<key>NSPrincipalClass</key>
	<string>NSApplication</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSLocalNetworkUsageDescription</key>
	<string>Project Transfer finds and connects to its copies on other computers on your local network.</string>
	<key>NSBonjourServices</key>
	<array>
		<string>_projtransfer._tcp</string>
	</array>
</dict>
</plist>
"#
    )
}

/// Escapes a path for use as an extended regex (pkill -f).
pub fn regex_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if "\\.^$|?*+()[]{}".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn current_uid() -> Result<u32> {
    let out = Command::new("id").arg("-u").output()?;
    String::from_utf8(out.stdout)?
        .trim()
        .parse()
        .context("could not read the user id")
}

fn refuse_root(uid: u32) -> Result<()> {
    if uid == 0 {
        bail!(
            "do not run the installer as root; an app installed by root cannot be replaced later without sudo. Run it as your own user"
        );
    }
    Ok(())
}

/// A scratch directory removed on drop.
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn install(root: &Path, dest: Option<PathBuf>, reopen: bool) -> Result<()> {
    refuse_root(current_uid()?)?;
    let home = PathBuf::from(std::env::var("HOME").context("HOME is not set")?);
    let dest = choose_destination(dest, writable_dir(Path::new("/Applications")), &home);
    std::fs::create_dir_all(&dest)
        .with_context(|| format!("could not create {}", dest.display()))?;
    let dest = dest.canonicalize()?;
    if !writable_dir(&dest) {
        bail!("{} is not writable; pass --dest <folder>", dest.display());
    }

    let version = app_version(root)?;
    let exe = build_release(root)?;

    let scratch = Scratch(std::env::temp_dir().join(format!("pt-install-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&scratch.0);
    std::fs::create_dir_all(&scratch.0)?;
    let staged = scratch.0.join(APP_NAME);
    make_bundle(root, &staged, &exe, &version)?;

    // Copy into a hidden folder inside the destination and verify there, so
    // the old copy is untouched until the new one is known to be whole.
    let hidden = make_hidden_dir(&dest)?;
    let new_app = hidden.join(APP_NAME);
    let copied = copy_and_verify(&staged, &new_app);
    if let Err(e) = copied {
        let _ = std::fs::remove_dir_all(&hidden);
        return Err(e);
    }

    let final_app = dest.join(APP_NAME);
    let closed = quit_running(&final_app);
    let swapped = swap_in(&new_app, &final_app, &hidden.join("previous.app"));
    if swapped.is_ok() {
        // A failed swap may have kept the old copy in there.
        let _ = std::fs::remove_dir_all(&hidden);
        // Registration is a convenience; a failure must not undo the install.
        let _ = Command::new(LSREGISTER).arg("-f").arg(&final_app).status();
    }
    // After a failed swap too, which put the old copy back.
    if reopen && closed {
        open_again(&final_app);
    }
    swapped?;
    println!("{}", final_app.display());
    Ok(())
}

fn make_hidden_dir(dest: &Path) -> Result<PathBuf> {
    for n in 0..100 {
        let dir = dest.join(format!(".install-{}-{n}", std::process::id()));
        if std::fs::create_dir(&dir).is_ok() {
            return Ok(dir);
        }
    }
    bail!("could not create a temporary folder in {}", dest.display())
}

fn make_bundle(root: &Path, app: &Path, exe: &Path, version: &str) -> Result<()> {
    let contents = app.join("Contents");
    let (macos, resources) = (contents.join("MacOS"), contents.join("Resources"));
    std::fs::create_dir_all(&macos)?;
    std::fs::create_dir_all(&resources)?;
    std::fs::write(contents.join("Info.plist"), info_plist(version))?;
    std::fs::write(contents.join("PkgInfo"), "APPL????")?;
    run(Command::new("plutil")
        .args(["-lint", "-s"])
        .arg(contents.join("Info.plist")))?;
    run(Command::new("ditto")
        .args(["--noextattr", "--norsrc"])
        .arg(exe)
        .arg(macos.join(EXECUTABLE)))?;
    make_icns(root, &resources.join("AppIcon.icns"))?;
    run(Command::new("codesign")
        .args(["--force", "--sign", "-"])
        .arg(app))?;
    verify(app)
}

fn make_icns(root: &Path, out: &Path) -> Result<()> {
    let source = image::open(root.join("assets/icon.png"))
        .context("assets/icon.png is missing; run `cargo xtask icon`")?
        .to_rgba8();
    let set = out.with_file_name("AppIcon.iconset");
    std::fs::create_dir_all(&set)?;
    for (name, px) in iconset_entries() {
        icon::resized(&source, px).save(set.join(name))?;
    }
    run(Command::new("iconutil")
        .args(["-c", "icns", "-o"])
        .arg(out)
        .arg(&set))?;
    // The iconset is input only; codesign rejects stray content.
    std::fs::remove_dir_all(&set)?;
    Ok(())
}

fn verify(app: &Path) -> Result<()> {
    run(Command::new("codesign")
        .args(["--verify", "--strict", "--deep"])
        .arg(app))
}

fn copy_and_verify(from: &Path, to: &Path) -> Result<()> {
    run(Command::new("ditto")
        .args(["--noextattr", "--norsrc"])
        .arg(from)
        .arg(to))?;
    verify(to)
}

/// How pgrep and pkill match the app: by its whole command line, among
/// their own ancestors too, since an update's installer descends from the
/// copy it closes.
const MATCH: [&str; 2] = ["-a", "-f"];

fn is_running(pattern: &str) -> bool {
    Command::new("pgrep")
        .args(MATCH)
        .arg(pattern)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Matches the app's process by its full command line. The end anchor keeps
/// `/A/Project Transfer` from also matching `/A/Project Transfer Beta`.
pub fn running_pattern(app: &Path) -> String {
    let exe = app.join("Contents/MacOS").join(EXECUTABLE);
    format!("^{}( |$)", regex_escape(&exe.to_string_lossy()))
}

/// Asks a running copy to quit, then kills it after ten seconds. Says
/// whether one was running.
fn quit_running(app: &Path) -> bool {
    let pattern = running_pattern(app);
    if !is_running(&pattern) {
        return false;
    }
    println!("Quitting the running Project Transfer");
    let _ = Command::new("pkill")
        .arg("-TERM")
        .args(MATCH)
        .arg(&pattern)
        .status();
    let deadline = Instant::now() + Duration::from_secs(10);
    while is_running(&pattern) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(200));
    }
    if is_running(&pattern) {
        let _ = Command::new("pkill")
            .arg("-KILL")
            .args(MATCH)
            .arg(&pattern)
            .status();
        std::thread::sleep(Duration::from_millis(500));
    }
    true
}

/// Old copy aside, new copy in, and the old one is only deleted by the
/// caller removing the hidden folder. On failure the old copy is restored.
fn swap_in(new_app: &Path, final_app: &Path, aside: &Path) -> Result<()> {
    let had_old = final_app.exists();
    if had_old {
        std::fs::rename(final_app, aside).context("could not move the old copy aside")?;
    }
    if let Err(e) = std::fs::rename(new_app, final_app) {
        if had_old && let Err(restore) = std::fs::rename(aside, final_app) {
            bail!(
                "could not install the new copy ({e}) and could not put the old one back ({restore}); it is kept at {}",
                aside.display()
            );
        }
        bail!("could not move the new copy into place: {e}; the old copy was restored");
    }
    Ok(())
}

#[cfg(test)]
#[path = "mac_tests.rs"]
mod tests;
