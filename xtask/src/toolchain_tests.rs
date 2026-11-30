use super::*;

const RUSTUP: &str = "cargo 1.94.1 (29ea6fb6a 2026-03-24)";
const HOMEBREW: &str = "cargo 1.98.0 (797e8a9bc 2026-08-05) (Homebrew)";

#[test]
fn the_version_is_read_from_what_cargo_says() {
    assert_eq!(parse_version(RUSTUP), Some((1, 94, 1)));
    assert_eq!(parse_version(&format!("{HOMEBREW}\n")), Some((1, 98, 0)));
    assert_eq!(
        parse_version("cargo 1.100.0-nightly (0123456789 2026-11-20)"),
        Some((1, 100, 0))
    );
    for not in [
        "",
        "cargo",
        "cargo 1.98",
        "cargo 1.x.0",
        "rustc 1.98.0 (88d9e12ae 2026-08-18)",
    ] {
        assert_eq!(parse_version(not), None, "{not}");
    }
}

#[test]
fn the_newest_wins_and_the_first_of_equals() {
    let rustup = (PathBuf::from("/home/me/.cargo/bin/cargo"), (1, 94, 1));
    let brew = (PathBuf::from("/opt/homebrew/bin/cargo"), (1, 98, 0));
    let intel = (PathBuf::from("/usr/local/bin/cargo"), (1, 98, 0));
    assert_eq!(newest(&[rustup.clone(), brew.clone()]), Some(&brew));
    assert_eq!(newest(&[brew.clone(), rustup]), Some(&brew));
    assert_eq!(newest(&[brew.clone(), intel]), Some(&brew));
    assert_eq!(newest(&[]), None);
}

#[test]
fn rust_is_looked_for_on_the_path_then_where_it_usually_is() {
    let home = Path::new("/Users/me");
    assert_eq!(
        usual_folders(None, Some(home.into()), true),
        vec![
            home.join(".cargo").join("bin"),
            "/opt/homebrew/bin".into(),
            "/usr/local/bin".into()
        ]
    );
    // CARGO_HOME moves rustup's, as it does for ./install and the app.
    assert_eq!(
        usual_folders(Some("/opt/cargo".into()), Some(home.into()), false),
        vec![Path::new("/opt/cargo").join("bin")]
    );

    let t = tempfile::tempdir().unwrap();
    let (usr, rustup, brew) = (
        t.path().join("usr"),
        t.path().join("rustup"),
        t.path().join("brew"),
    );
    // What a Mac app's update gives the installer: launchd's PATH, then
    // the folder of the cargo the app found.
    let path = std::env::join_paths([&usr, Path::new("relative"), &rustup]).unwrap();
    assert_eq!(
        folders(Some(&path), &[rustup.clone(), brew.clone()]),
        vec![usr, rustup, brew.clone()]
    );
    assert_eq!(folders(None, std::slice::from_ref(&brew)), vec![brew]);
}

#[test]
fn the_chosen_cargo_s_folder_comes_first_on_the_path() {
    let t = tempfile::tempdir().unwrap();
    let (usr, rustup, brew) = (
        t.path().join("usr"),
        t.path().join("rustup"),
        t.path().join("brew"),
    );
    let path = std::env::join_paths([&usr, &rustup, &brew]).unwrap();
    let ahead = first_on_path(&brew.join("cargo"), Some(&path)).unwrap();
    let searched: Vec<PathBuf> = std::env::split_paths(&ahead).collect();
    assert_eq!(searched, vec![brew.clone(), usr, rustup]);
    assert_eq!(first_on_path(&brew.join("cargo"), None), None);
}

/// A cargo that prints `said` and exits with `code`.
#[cfg(unix)]
fn fake_cargo(dir: &Path, said: &str, code: i32) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir).unwrap();
    let file = dir.join("cargo");
    std::fs::write(&file, format!("#!/bin/sh\necho '{said}'\nexit {code}\n")).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    file
}

#[cfg(unix)]
#[test]
fn an_update_builds_with_the_newest_rust_found() {
    // As on the Mac where updates first failed: the app found rustup's
    // Rust, left at 1.94.1, while the source needs 1.95 and Homebrew's is
    // 1.98.0.
    let t = tempfile::tempdir().unwrap();
    let (usr, rustup, broken, brew) = (
        t.path().join("usr"),
        t.path().join("rustup"),
        t.path().join("broken"),
        t.path().join("brew"),
    );
    std::fs::create_dir_all(&usr).unwrap();
    fake_cargo(&rustup, RUSTUP, 0);
    // Newer by what it prints, but it fails, as rustup's does without Rust.
    fake_cargo(&broken, "cargo 1.99.0 (0000000 2026-10-01)", 1);
    let homebrew = fake_cargo(&brew, HOMEBREW, 0);
    let path = std::env::join_paths([&usr, &rustup]).unwrap();
    let usual = [rustup.clone(), broken, brew.clone()];

    let chosen = choose(None, Some(&path), &usual, t.path());
    assert_eq!(chosen.program, homebrew);
    let searched: Vec<PathBuf> = std::env::split_paths(chosen.path.as_ref().unwrap()).collect();
    assert_eq!(searched, vec![brew, usr, rustup]);

    // `cargo xtask` names the cargo running it, which builds as it is.
    let named = choose(Some("/rust/cargo".into()), Some(&path), &usual, t.path());
    let named_as_is = Cargo {
        program: "/rust/cargo".into(),
        path: None,
    };
    assert_eq!(named, named_as_is);
}

#[test]
fn without_any_rust_found_the_path_s_cargo_is_left_to_fail() {
    let t = tempfile::tempdir().unwrap();
    let path = std::env::join_paths([t.path()]).unwrap();
    let plain = Cargo {
        program: "cargo".into(),
        path: None,
    };
    assert_eq!(choose(None, Some(&path), &[], t.path()), plain);
}
