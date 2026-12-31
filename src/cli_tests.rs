use super::*;

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn said(a: &[&str], home: Option<&Path>) -> String {
    answer(&args(a), home).unwrap().unwrap()
}

fn problem(a: &[&str], home: &Path) -> String {
    answer(&args(a), Some(home))
        .unwrap()
        .unwrap_err()
        .to_string()
}

#[test]
fn the_version_is_the_crates() {
    let want = format!("Project Transfer {}", env!("CARGO_PKG_VERSION"));
    for flag in ["--version", "-V"] {
        assert_eq!(said(&[flag], None), want);
    }
}

#[test]
fn help_names_the_data_folder_in_use() {
    let text = said(&["--help"], Some(Path::new("/data/pt")));
    assert!(text.contains("PROJECT_TRANSFER_HOME  The data folder, now /data/pt"));
    assert!(text.contains("project-transfer restore FILE"), "{text}");
    for same in [&["-h"][..], &["backup", "--help"], &["environment", "-h"]] {
        assert_eq!(said(same, None), help(None), "{same:?}");
    }
}

#[test]
fn anything_else_opens_the_window() {
    for a in [&[][..], &["--bogus"], &["/some/file"], &["Backup"]] {
        assert!(answer(&args(a), None).is_none(), "{a:?}");
    }
}

#[test]
fn what_is_typed_wrong_is_said_and_nothing_is_done() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    for (typed, says) in [
        (&["restore"][..], "Name the backup to restore"),
        (&["backup", "--all"], "There is no option --all."),
        (&["backup", "--confirm"], "There is no option --confirm."),
        (&["backup", "my", "projects.json"], "Put quotes around"),
        (&["environment", "now"], "nothing to say after environment"),
    ] {
        let problem = problem(typed, &home);
        assert!(problem.contains(says), "{typed:?}: {problem}");
    }
    assert!(!home.exists());
}

#[test]
fn the_command_to_copy_names_the_program_whatever_is_in_its_path() {
    let typed = typed_backup(Path::new("/opt/It's here/project-transfer"));
    if cfg!(windows) {
        let want = "& '/opt/It''s here/project-transfer' backup | Out-Host";
        assert_eq!(typed, want);
    } else {
        assert_eq!(typed, r"'/opt/It'\''s here/project-transfer' backup");
        let dirs = std::env::var_os("PATH").unwrap();
        let dir = std::env::split_paths(&dirs).next().unwrap();
        let there = typed_backup(&dir.join("project-transfer"));
        assert_eq!(there, "project-transfer backup");
    }
}

/// It needs no data folder, and tells what the app's own program tells.
#[test]
fn environment_lists_what_is_here() {
    let text = said(&["environment"], None);
    let version = format!("System\n  Project Transfer: {VERSION}\n  OS: ");
    assert!(text.starts_with(&version), "{text}");
    for section in ["\nShells\n", "\nVolumes\n", "\nTools\n"] {
        assert!(text.contains(section), "{text}");
    }
}
