use super::*;

const MAC_EXE: &str = "/Applications/Project Transfer.app/Contents/MacOS/project-transfer";
const LINUX_EXE: &str = "/home/me/.local/bin/project-transfer";

/// An empty file that counts as a program.
fn tool(dir: &Path, name: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, "").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    p
}

fn search(dirs: &[&Path]) -> OsString {
    std::env::join_paths(dirs).unwrap()
}

#[test]
fn the_install_folder_is_where_the_installer_put_it() {
    let ok = |exe: &str, os| install_folder(Path::new(exe), os).unwrap();
    assert_eq!(ok(MAC_EXE, Os::MacOs), Path::new("/Applications"));
    assert_eq!(
        ok(
            "/Users/me/Applications/Project Transfer.app/Contents/MacOS/project-transfer",
            Os::MacOs
        ),
        Path::new("/Users/me/Applications")
    );
    assert_eq!(
        ok(
            "C:/Users/me/AppData/Local/Programs/Project Transfer/Project Transfer.exe",
            Os::Windows
        ),
        Path::new("C:/Users/me/AppData/Local/Programs/Project Transfer")
    );
    assert_eq!(ok(LINUX_EXE, Os::Linux), Path::new("/home/me/.local/bin"));
    // Linux marks a binary that was replaced while it ran.
    assert_eq!(
        ok("/home/me/.local/bin/project-transfer (deleted)", Os::Linux),
        Path::new("/home/me/.local/bin")
    );
    for (exe, os, name) in [
        (
            "/Applications/Project Transfer 2.app/Contents/MacOS/project-transfer",
            Os::MacOs,
            "Project Transfer.app",
        ),
        (
            "/Users/me/dev/target/release/project-transfer",
            Os::MacOs,
            "Project Transfer.app",
        ),
        (
            "C:/dev/target/release/project-transfer.exe",
            Os::Windows,
            "Project Transfer.exe",
        ),
        ("/home/me/bin/pt", Os::Linux, "project-transfer"),
    ] {
        let e = install_folder(Path::new(exe), os).unwrap_err();
        assert!(
            e.contains(&format!("under its own name, {name}.")),
            "{exe}: {e}"
        );
    }
}

#[test]
fn cargo_is_found_in_cargo_home_and_added_to_path() {
    let t = tempfile::tempdir().unwrap();
    let empty = t.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    let home = t.path().join("home");
    let bin = home.join(".cargo").join("bin");
    let cargo = tool(&bin, "cargo");
    let path = search(&[&empty]);
    let dirs = cargo_dirs(None, Some(home.clone()), Os::Linux);
    assert_eq!(find_tool("cargo", Some(&path), &dirs), Some(cargo.clone()));

    let i = installer(&cargo, Path::new("/Apps"), Some(&path), Os::Linux);
    let searched: Vec<PathBuf> = std::env::split_paths(i.path.as_ref().unwrap()).collect();
    assert_eq!(searched, vec![empty, bin]);

    // CARGO_HOME moves it, as it does for rustup and ./install.
    assert_eq!(
        cargo_dirs(Some("/opt/cargo".into()), Some(home), Os::Linux),
        vec![Path::new("/opt/cargo").join("bin")]
    );
    // Homebrew's Rust on a Mac, on Apple silicon and Intel.
    let mac = cargo_dirs(None, Some("/Users/me".into()), Os::MacOs);
    assert!(mac.ends_with(&["/opt/homebrew/bin".into(), "/usr/local/bin".into()]));
}

#[test]
fn a_tool_on_path_wins_and_path_is_kept() {
    let t = tempfile::tempdir().unwrap();
    let on_path = tool(&t.path().join("bin"), "cargo");
    tool(&t.path().join("home").join(".cargo").join("bin"), "cargo");
    let path = search(&[&t.path().join("bin")]);
    let dirs = cargo_dirs(None, Some(t.path().join("home")), Os::Linux);
    let found = find_tool("cargo", Some(&path), &dirs).unwrap();
    assert_eq!(found, on_path);
    assert_eq!(
        installer(&found, Path::new("/Apps"), Some(&path), Os::Linux).path,
        None
    );
}

#[cfg(unix)]
#[test]
fn non_executables_are_not_tools() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("bin");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("cc"), "").unwrap();
    assert_eq!(find_tool("cc", Some(&search(&[&dir])), &[]), None);
}

#[test]
fn what_stops_an_update_is_said() {
    let t = tempfile::tempdir().unwrap();
    tool(&t.path().join("cargo").join("bin"), "cargo");
    let cc = t.path().join("cc");
    tool(&cc, "cc");
    let path = search(&[&cc]);
    let empty = search(&[&t.path().join("empty")]);
    let yes = |_: &Path| true;
    let no = |_: &Path| false;
    let linux = Computer {
        exe: Path::new(LINUX_EXE),
        os: Os::Linux,
        path: Some(&path),
        cargo_home: Some(t.path().join("cargo")),
        home: None,
        apple_tools: false,
        writable: &yes,
    };
    let i = plan(&linux).unwrap();
    assert_eq!(
        i.build.program,
        t.path().join("cargo").join("bin").join("cargo")
    );
    assert!(
        i.install
            .args
            .contains(&OsString::from("/home/me/.local/bin"))
    );

    let e = plan(&Computer {
        cargo_home: Some(t.path().join("nowhere")),
        ..linux.clone()
    })
    .unwrap_err();
    assert_eq!(
        e,
        "Updating needs Rust, which this computer doesn't have. Install it from rustup.rs, \
         then reopen Project Transfer."
    );
    let e = plan(&Computer {
        path: Some(&empty),
        ..linux.clone()
    })
    .unwrap_err();
    assert!(e.starts_with("Updating needs a C compiler"), "{e}");
    let e = plan(&Computer {
        writable: &no,
        ..linux.clone()
    })
    .unwrap_err();
    assert_eq!(
        e,
        "Project Transfer can't update itself because you can't change /home/me/.local/bin. \
         Update it with the installer instead."
    );

    // A Mac's /usr/bin/cc is there either way; Apple's tools are what count.
    let mac = Computer {
        exe: Path::new(MAC_EXE),
        os: Os::MacOs,
        ..linux.clone()
    };
    let e = plan(&mac).unwrap_err();
    assert!(
        e.starts_with("Updating needs Apple's command line tools"),
        "{e}"
    );
    assert!(
        plan(&Computer {
            apple_tools: true,
            ..mac
        })
        .is_ok()
    );
}

#[cfg(unix)]
#[test]
fn writable_asks_without_changing_anything() {
    let t = tempfile::tempdir().unwrap();
    assert!(writable_dir(t.path()));
    assert!(std::fs::read_dir(t.path()).unwrap().next().is_none());
    assert!(!writable_dir(&t.path().join("missing")));
}

#[test]
fn the_installer_is_built_then_run_on_its_own() {
    let cargo = Path::new("/home/me/.cargo/bin/cargo");
    let i = installer(cargo, Path::new("/Apps"), None, Os::Linux);
    let build = ["build", "--package", "xtask", "--target-dir", "target"];
    let build = Step {
        program: cargo.into(),
        args: build.map(OsString::from).into(),
    };
    assert_eq!(i.build, build);
    // Not through cargo, so neither cargo nor rustup is an ancestor of the
    // app it reopens, or leaves its variables in that app's environment.
    let install = Step {
        program: Path::new("target").join("debug").join("xtask"),
        args: ["install", "--dest", "/Apps", "--reopen"]
            .map(OsString::from)
            .into(),
    };
    assert_eq!(i.install, install);
    let windows = installer(cargo, Path::new("/Apps"), None, Os::Windows);
    let exe = Path::new("target").join("debug").join("xtask.exe");
    assert_eq!(windows.install.program, exe);
}
