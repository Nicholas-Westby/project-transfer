//! Apple's developer tools, and what stands in for them and for Java: the
//! programs of those names in `/usr/bin` only hand on to one that is
//! installed somewhere else.

use super::ask::{Answer, ask};
use super::{Fact, fact};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The stand-ins for developer tools, of the programs that are asked here.
pub const STAND_INS: [&str; 7] = ["cc", "clang", "gcc", "git", "make", "python3", "swiftc"];

/// What `program` hands on to, or itself where it is no stand-in. None is
/// ever started: one whose tool isn't installed opens a window that offers
/// it. And one that nobody used lately has Xcode look for its tool, which
/// takes seconds, and again each time if it is ended before that.
pub fn itself(program: &Path, by: Instant) -> Option<PathBuf> {
    let name = program.strip_prefix("/usr/bin").ok().and_then(Path::to_str);
    match name {
        Some("java") => java(set("JAVA_HOME"), by),
        // With a toolchain that its user named, only the stand-in knows
        // which is meant. It has its tools, so it opens no window.
        Some(name) if STAND_INS.contains(&name) => match set("TOOLCHAINS") {
            None => in_folder(&developer_folder()?, name),
            Some(_) => developer_folder().map(|_| program.into()),
        },
        _ => Some(program.into()),
    }
}

fn set(var: &str) -> Option<OsString> {
    std::env::var_os(var).filter(|value| !value.is_empty())
}

/// The tool `name` in the developer `folder`, Xcode's or the smaller one.
fn in_folder(folder: &Path, name: &str) -> Option<PathBuf> {
    let places = ["usr/bin", "Toolchains/XcodeDefault.xctoolchain/usr/bin"];
    let mut all = places.iter().map(|p| folder.join(p).join(name));
    all.find(|f| f.is_file())
}

/// The Java that a command gets: the one in the folder that `JAVA_HOME`
/// names, or the one that macOS picks of those installed.
fn java(home: Option<OsString>, by: Instant) -> Option<PathBuf> {
    let there = |home: &Path| Some(home.join("bin/java")).filter(|f| f.is_file());
    if let Some(own) = home.and_then(|h| there(Path::new(&h))) {
        return Some(own);
    }
    // It only looks, and fails where there is none.
    match ask(Path::new("/usr/libexec/java_home"), &[], by) {
        Answer::Said(home) => there(Path::new(home.lines().next()?)),
        _ => None,
    }
}

/// Where Apple's compilers and Git are, if they are installed: what
/// `DEVELOPER_DIR` names, what its user chose with `xcode-select`, or where
/// they usually are.
fn developer_folder() -> Option<PathBuf> {
    let link = || std::fs::read_link("/var/db/xcode_select_link").ok();
    let chosen = set("DEVELOPER_DIR").map(PathBuf::from).or_else(link);
    let usual = [
        "/Applications/Xcode.app",
        "/Library/Developer/CommandLineTools",
    ];
    with_tools(chosen, usual.map(PathBuf::from).to_vec())
}

/// `chosen` alone if there is one, also where it is gone: the stand-ins look
/// nowhere else then. It can be the app that has the folder in it.
fn with_tools(chosen: Option<PathBuf>, usual: Vec<PathBuf>) -> Option<PathBuf> {
    let all = chosen.map_or(usual, |c| vec![c]).into_iter();
    let mut folders = all.flat_map(|f| [f.join("Contents/Developer"), f]);
    folders.find(|f| f.join("usr/bin").is_dir())
}

/// Xcode's version, if that is what builds here, and the SDK's.
pub fn xcode() -> Vec<Fact> {
    let Some(folder) = developer_folder() else {
        let none = "not installed, or not where xcode-select says";
        return vec![fact("Apple's developer tools", none)];
    };
    let mut all = Vec::new();
    // Beside the tools in Xcode's own folder.
    let info = folder.with_file_name("version.plist");
    let info = std::fs::read_to_string(info).unwrap_or_default();
    all.extend(in_plist(&info, "CFBundleShortVersionString").map(|v| fact("Xcode", v)));
    let sdks = ["Platforms/MacOSX.platform/Developer/SDKs", "SDKs"];
    let settings = sdks.map(|s| folder.join(s).join("MacOSX.sdk/SDKSettings.json"));
    let json = settings.iter().find_map(|f| std::fs::read(f).ok());
    let json = json.and_then(|j| serde_json::from_slice::<serde_json::Value>(&j).ok());
    let version = json.and_then(|j| Some(j.get("Version")?.as_str()?.to_string()));
    all.extend(version.map(|v| fact("macOS SDK", v)));
    all
}

/// The text after `key` in the list that `plist` is.
fn in_plist(plist: &str, key: &str) -> Option<String> {
    let (_, rest) = plist.split_once(&format!("<key>{key}</key>"))?;
    let (_, rest) = rest.split_once("<string>")?;
    Some(rest.split_once("</string>")?.0.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;

    fn soon() -> Instant {
        Instant::now() + Duration::from_secs(60)
    }

    #[test]
    fn a_stand_in_is_never_what_runs() {
        let away = |p: &Path| p.is_file() && !p.starts_with("/usr/bin");
        // This computer builds with them, by a toolchain of its user's or not.
        let own = set("TOOLCHAINS").is_some();
        for name in ["git", "make", "cc"] {
            let tool = itself(&Path::new("/usr/bin").join(name), soon()).expect(name);
            assert!(own || away(&tool), "{tool:?}");
        }
        // Java needn't be there.
        let java = itself(Path::new("/usr/bin/java"), soon());
        assert!(java.as_deref().is_none_or(away), "{java:?}");
        for own in ["/bin/zsh", "/usr/bin/ruby", "/opt/homebrew/bin/git"] {
            let own = Path::new(own);
            assert_eq!(itself(own, soon()).as_deref(), Some(own));
        }
    }

    #[test]
    fn the_java_in_java_home_goes_first() {
        let dir = tempfile::tempdir().unwrap();
        let home = |f: &Path| Some(f.as_os_str().to_owned());
        fs::create_dir(dir.path().join("bin")).unwrap();
        // One that isn't there counts for nothing.
        assert_eq!(java(home(dir.path()), soon()), java(None, soon()));
        let own = dir.path().join("bin/java");
        fs::write(&own, "").unwrap();
        assert_eq!(java(home(dir.path()), soon()), Some(own));
    }

    #[test]
    fn the_folder_that_was_chosen_counts_alone() {
        let dir = tempfile::tempdir().unwrap();
        let of = |name: &str| dir.path().join(name);
        let (app, line, gone) = (of("Xcode.app"), of("CommandLineTools"), of("Old.app"));
        let inside = app.join("Contents/Developer");
        for folder in [&inside, &line] {
            fs::create_dir_all(folder.join("usr/bin")).unwrap();
        }
        let usual = vec![app.clone(), line.clone()];
        let chosen = |f: Option<&PathBuf>| with_tools(f.cloned(), usual.clone());
        assert_eq!(chosen(None).as_ref(), Some(&inside));
        assert_eq!(chosen(Some(&line)).as_ref(), Some(&line));
        // By the app, or by the folder in it.
        for named in [&app, &inside] {
            assert_eq!(chosen(Some(named)).as_ref(), Some(&inside));
        }
        // A stand-in looks nowhere else for one that was removed.
        assert_eq!(chosen(Some(&gone)), None);
    }

    #[test]
    fn a_version_is_read_from_a_list_of_keys() {
        let plist = "<plist><dict><key>BuildVersion</key>\n<string>3</string>\n\
                     <key>CFBundleShortVersionString</key>\n\t<string>26.1</string></dict></plist>";
        assert_eq!(
            in_plist(plist, "CFBundleShortVersionString").unwrap(),
            "26.1"
        );
        assert_eq!(in_plist(plist, "Missing"), None);
    }
}
