use super::*;

#[test]
fn a_user_install_goes_in_their_own_folders() {
    let home = Path::new("/home/me");
    let want = Layout {
        bin: "/home/me/.local/bin".into(),
        applications: "/home/me/.local/share/applications".into(),
        icons: "/home/me/.local/share/icons/hicolor".into(),
    };
    assert_eq!(Layout::for_user(home, None), want);
    // The XDG spec says to ignore a relative path.
    assert_eq!(Layout::for_user(home, Some("data".into())), want);
    let moved = Layout::for_user(home, Some("/data/me".into()));
    assert_eq!(moved.applications, Path::new("/data/me/applications"));
    assert_eq!(moved.icons, Path::new("/data/me/icons/hicolor"));
    assert_eq!(moved.bin, want.bin);
}

#[test]
fn an_install_for_everyone_goes_under_usr_local() {
    let l = Layout::for_all_users();
    assert_eq!(l.bin, Path::new("/usr/local/bin"));
    assert_eq!(l.applications, Path::new("/usr/local/share/applications"));
    assert_eq!(l.icons, Path::new("/usr/local/share/icons/hicolor"));
}

#[test]
fn the_launcher_matches_the_window_and_names_its_icon() {
    let entry = desktop_entry(Path::new("/home/me/.local/bin/project-transfer")).unwrap();
    let lines: Vec<&str> = entry.lines().collect();
    assert_eq!(lines[0], "[Desktop Entry]");
    for line in [
        "Type=Application",
        "Name=Project Transfer",
        "Exec=\"/home/me/.local/bin/project-transfer\"",
        "Icon=project-transfer",
        "StartupWMClass=project-transfer",
        "Categories=Development;Utility;",
        "Terminal=false",
    ] {
        assert!(lines.contains(&line), "{line} is missing from\n{entry}");
    }
}

#[test]
fn exec_quotes_what_the_spec_reserves() {
    // As they appear in the file, string escapes and all.
    for (path, line) in [
        ("/opt/My Apps/pt", r#""/opt/My Apps/pt""#),
        ("/a$b", r#""/a\\$b""#),
        ("/a\"b", r#""/a\\"b""#),
        ("/a`b", r#""/a\\`b""#),
        (r"/a\b", r#""/a\\\\b""#),
        ("/100%/pt", r#""/100%%/pt""#),
        ("/~me/it's;(1)", r#""/~me/it's;(1)""#),
    ] {
        assert_eq!(exec_arg(path), line, "{path}");
    }
}

#[test]
fn a_path_no_launcher_can_name_is_refused() {
    let err = desktop_entry(Path::new("/a\nb/pt")).unwrap_err();
    assert!(err.to_string().contains("--dest"), "{err}");
}

#[test]
fn every_icon_size_is_drawn_at_that_size() {
    let dir = tempfile::tempdir().unwrap();
    install_icons(&crate::repo_root(), dir.path()).unwrap();
    for px in ICON_SIZES {
        let path = dir
            .path()
            .join(format!("{px}x{px}/apps/project-transfer.png"));
        let img = image::open(&path).unwrap();
        assert_eq!((img.width(), img.height()), (px, px), "{}", path.display());
    }
}

#[test]
fn a_replaced_file_leaves_no_temp_file_behind() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project-transfer.desktop");
    write_replacing(&path, b"old").unwrap();
    write_replacing(&path, b"new").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"new");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn a_missing_keyboard_library_comes_with_the_one_command_to_run() {
    let command = "sudo apt update && sudo apt install libxkbcommon-x11-0";
    let advice = missing_library_advice(Some(command));
    assert!(
        advice.starts_with("Project Transfer can't open on X11 without libxkbcommon-x11"),
        "{advice}"
    );
    // On a line of its own, to select and copy.
    assert!(
        advice.ends_with(&format!("open Project Transfer:\n\n{command}")),
        "{advice}"
    );
    let unknown = missing_library_advice(None);
    assert!(
        unknown.ends_with("Install it with your package manager, then open Project Transfer."),
        "{unknown}"
    );
    for text in [advice, unknown] {
        assert!(text.lines().all(|line| line.len() < 80), "{text}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_running_program_is_found_by_its_file() {
    let me = std::fs::read_link("/proc/self/exe").unwrap();
    let uid = owner(Path::new("/proc/self"));
    let ids = running(&me, uid);
    assert!(ids.contains(&std::process::id().to_string()), "{ids:?}");
    assert!(running(Path::new("/no/such/program"), uid).is_empty());
}
