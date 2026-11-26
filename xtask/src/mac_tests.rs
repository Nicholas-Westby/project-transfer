use super::*;

#[test]
fn destination_prefers_flag_then_system_then_home() {
    let home = Path::new("/Users/me");
    assert_eq!(
        choose_destination(Some("/x".into()), true, home),
        PathBuf::from("/x")
    );
    assert_eq!(
        choose_destination(None, true, home),
        PathBuf::from("/Applications")
    );
    assert_eq!(
        choose_destination(None, false, home),
        PathBuf::from("/Users/me/Applications")
    );
}

#[test]
fn iconset_covers_all_sizes() {
    let entries = iconset_entries();
    let mut sizes: Vec<u32> = entries.iter().map(|e| e.1).collect();
    sizes.sort();
    sizes.dedup();
    assert_eq!(sizes, vec![16, 32, 64, 128, 256, 512, 1024]);
    assert!(entries.contains(&("icon_512x512@2x.png".to_string(), 1024)));
    assert!(entries.contains(&("icon_16x16.png".to_string(), 16)));
}

#[test]
fn plist_has_required_keys() {
    let p = info_plist("1.2.3");
    for needle in [
        "<string>local.project-transfer</string>",
        "<key>CFBundleShortVersionString</key>\n\t<string>1.2.3</string>",
        "<key>CFBundleVersion</key>\n\t<string>1.2.3</string>",
        "<key>LSMinimumSystemVersion</key>\n\t<string>12.0</string>",
        "<key>NSLocalNetworkUsageDescription</key>\n\t<string>Project Transfer finds and connects to its copies on other computers on your local network.</string>",
        "<array>\n\t\t<string>_projtransfer._tcp</string>",
        "<key>CFBundleIconFile</key>\n\t<string>AppIcon</string>",
    ] {
        assert!(p.contains(needle), "missing {needle}");
    }
}

#[test]
fn root_is_refused() {
    assert!(refuse_root(0).is_err());
    assert!(refuse_root(501).is_ok());
}

// Elsewhere the path joins with that system's separator; the pattern is
// only ever matched on a Mac.
#[cfg(target_os = "macos")]
#[test]
fn running_pattern_is_anchored_at_both_ends() {
    let p = running_pattern(Path::new("/Apps/Project Transfer.app"));
    assert!(
        p.starts_with("^/Apps/Project Transfer\\.app/Contents/MacOS/"),
        "{p}"
    );
    assert!(p.ends_with("( |$)"), "{p}");
}

#[test]
fn regex_escape_handles_paths() {
    assert_eq!(regex_escape("/a b/P.app"), "/a b/P\\.app");
}

#[test]
fn swap_replaces_and_restores() {
    let dir = tempfile::tempdir().unwrap();
    let (new, fin, aside) = (
        dir.path().join("new"),
        dir.path().join("final"),
        dir.path().join("aside"),
    );
    std::fs::create_dir(&new).unwrap();
    std::fs::write(new.join("v"), "new").unwrap();
    std::fs::create_dir(&fin).unwrap();
    std::fs::write(fin.join("v"), "old").unwrap();
    swap_in(&new, &fin, &aside).unwrap();
    assert_eq!(std::fs::read_to_string(fin.join("v")).unwrap(), "new");
    assert_eq!(std::fs::read_to_string(aside.join("v")).unwrap(), "old");

    // A missing new copy must put the old one back.
    let gone = dir.path().join("gone");
    let aside2 = dir.path().join("aside2");
    assert!(swap_in(&gone, &fin, &aside2).is_err());
    assert_eq!(std::fs::read_to_string(fin.join("v")).unwrap(), "new");
}

#[test]
fn open_args_forward_the_data_home() {
    let env = [
        (
            "PROJECT_TRANSFER_HOME".to_string(),
            "/tmp/pt home".to_string(),
        ),
        ("RUST_LOG".to_string(), "debug".to_string()),
    ];
    let args = open_args(Path::new("/Apps/Project Transfer.app"), &env);
    let want = [
        "-n",
        "--env",
        "PROJECT_TRANSFER_HOME=/tmp/pt home",
        "--env",
        "RUST_LOG=debug",
        "/Apps/Project Transfer.app",
    ];
    assert_eq!(args, want.map(std::ffi::OsString::from));
}

#[test]
fn only_the_data_home_and_log_level_are_forwarded() {
    let set = |k: &str| match k {
        "PROJECT_TRANSFER_HOME" => Some("/h".to_string()),
        "HOME" | "PATH" => Some("x".to_string()),
        _ => None,
    };
    let want = vec![("PROJECT_TRANSFER_HOME".to_string(), "/h".to_string())];
    assert_eq!(forwarded(set), want);
}

// An update's installer runs as a descendant of the copy it closes, and
// macOS pgrep leaves out its own ancestors unless asked. This test process
// stands in for that copy.
#[cfg(target_os = "macos")]
#[test]
fn a_copy_is_found_by_an_installer_it_started() {
    let me = std::env::current_exe().unwrap();
    let pattern = format!("^{}( |$)", regex_escape(&me.to_string_lossy()));
    assert!(is_running(&pattern), "{pattern}");
}
