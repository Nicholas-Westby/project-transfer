use super::*;
use crate::update::testing::fake_installer as fake;

fn marker(version: &str, started_ms: i64) -> Marker {
    Marker {
        version: version.into(),
        from: "0.1.94".into(),
        folder: "/tmp/pt-update-0123456789ab".into(),
        pid: 4242,
        started_ms,
    }
}

#[test]
fn folders_are_new_and_private() {
    let t = tempfile::tempdir().unwrap();
    let a = new_folder(&t.path().join("scratch")).unwrap();
    let b = new_folder(&t.path().join("scratch")).unwrap();
    assert_ne!(a, b);
    for f in [&a, &b] {
        let name = f.file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("pt-update-") && name.len() == 22, "{name}");
        assert!(f.is_dir());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(f).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
        }
    }
}

#[test]
fn a_started_installer_writes_its_log_where_it_runs() {
    let t = tempfile::tempdir().unwrap();
    let log = t.path().join("update.log");
    let mut i = fake(3);
    let extra = t.path().join("tools");
    let path = std::env::join_paths([extra.clone(), "/usr/bin".into(), "/bin".into()]).unwrap();
    i.path = Some(path);
    // The build step's output comes first, and stays.
    std::fs::write(&log, "built\n").unwrap();
    let path = i.path.as_deref();
    let status = start(&i.install, path, t.path(), &log)
        .unwrap()
        .wait()
        .unwrap();
    assert_eq!(status.code(), Some(3));
    let text = std::fs::read_to_string(&log).unwrap();
    assert!(text.starts_with("built\n"), "{text}");
    assert!(text.contains("Compiling graviola"), "{text}");
    assert!(text.contains("error: could not compile"), "{text}");
    assert!(text.contains(&extra.display().to_string()), "{text}");
    assert!(t.path().join("made-here").exists());
}

#[test]
fn failure_line_prefers_the_last_error() {
    let build = "   Compiling graviola v0.4.6\nerror[E0425]: cannot find value `x`\n  --> src/lib.rs:1:1\n\
                 error: could not compile `project-transfer` (lib) due to 1 previous error\n\n";
    assert_eq!(
        failure_line(build).as_deref(),
        Some("error: could not compile `project-transfer` (lib) due to 1 previous error")
    );
    let swap =
        "Quitting the running Project Transfer\nError: could not move the new copy into place\n";
    assert_eq!(
        failure_line(swap).as_deref(),
        Some("Error: could not move the new copy into place")
    );
    let quiet = "   Compiling a v1.0.0\n   Compiling b v2.0.0\r\n";
    assert_eq!(failure_line(quiet).as_deref(), Some("Compiling b v2.0.0"));
    assert_eq!(last_line(quiet).as_deref(), Some("Compiling b v2.0.0"));
    assert_eq!(failure_line(" \n"), None);
}

#[test]
fn resume_reports_an_installed_update() {
    let me = Version(0, 1, 95);
    assert_eq!(
        resume(&marker("0.1.95", 0), me, true, 1_000),
        Resume::Updated
    );
    // A newer one installed by hand counts too.
    assert_eq!(
        resume(&marker("0.1.95", 0), Version(0, 1, 97), false, 1_000),
        Resume::Updated
    );
}

#[test]
fn resume_keeps_a_running_installer() {
    let me = Version(0, 1, 94);
    let started = 1_000_000;
    let now = started + 20 * 60 * 1000;
    assert_eq!(
        resume(&marker("0.1.95", started), me, true, now),
        Resume::Running
    );
}

#[test]
fn resume_gives_up_on_an_old_marker() {
    // A pid that is alive this long after is most likely another program's.
    let me = Version(0, 1, 94);
    let now = 3 * 60 * 60 * 1000;
    assert_eq!(resume(&marker("0.1.95", 0), me, true, now), Resume::Failed);
}

#[test]
fn resume_reports_a_failed_update() {
    let me = Version(0, 1, 94);
    assert_eq!(
        resume(&marker("0.1.95", 0), me, false, 1_000),
        Resume::Failed
    );
    assert_eq!(resume(&marker("junk", 0), me, false, 1_000), Resume::Failed);
}

#[test]
fn markers_round_trip_and_clear() {
    let home = tempfile::tempdir().unwrap();
    assert_eq!(read_marker(home.path()), None);
    let m = marker("0.1.95", 1_764_000_000_000);
    write_marker(home.path(), &m).unwrap();
    assert_eq!(read_marker(home.path()), Some(m));
    clear_marker(home.path());
    assert_eq!(read_marker(home.path()), None);
    std::fs::write(home.path().join("update.json"), "{ not json").unwrap();
    assert_eq!(read_marker(home.path()), None);
}

#[test]
fn remove_folder_refuses_other_names() {
    let t = tempfile::tempdir().unwrap();
    for name in [
        "important",
        "pt-update-",
        "pt-update-../../x",
        "pt-update-0123456789zz",
    ] {
        let dir = t.path().join(name);
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("keep.txt"), "keep").unwrap_or(());
        assert!(!remove_folder(&dir, None, Duration::ZERO), "{name}");
    }
    assert!(t.path().join("important/keep.txt").exists());
    let ours = new_folder(t.path()).unwrap();
    std::fs::create_dir_all(ours.join("target/release")).unwrap();
    std::fs::write(ours.join("target/release/x"), "built").unwrap();
    assert!(remove_folder(&ours, None, Duration::ZERO));
    assert!(!ours.exists());
    // Already gone is done.
    assert!(remove_folder(&ours, None, Duration::ZERO));
}

#[test]
fn a_sweep_takes_only_old_download_folders() {
    let t = tempfile::tempdir().unwrap();
    let left = new_folder(t.path()).unwrap();
    let other = t.path().join("pt-update-notes");
    std::fs::create_dir(&other).unwrap();
    std::fs::create_dir_all(left.join("target/release")).unwrap();
    std::fs::write(left.join("target/release/x"), "built").unwrap();
    sweep(t.path(), ABANDONED);
    assert!(left.exists(), "another copy may be building in it");
    std::thread::sleep(Duration::from_millis(50));
    sweep(t.path(), Duration::from_millis(20));
    assert!(!left.exists());
    assert!(other.exists(), "not one of ours");
    sweep(&t.path().join("gone"), ABANDONED);
}

#[test]
fn alive_knows_this_process_and_a_finished_one() {
    assert!(alive(std::process::id()));
    let t = tempfile::tempdir().unwrap();
    let log = t.path().join("log");
    let mut child = start(&fake(0).install, None, t.path(), &log).unwrap();
    let pid = child.id();
    child.wait().unwrap();
    assert!(!alive(pid));
    assert!(!alive(0));
}

// The installer cargo built lives under the source folder. The name here
// is one nothing in this repository's own folders has, so a lookup in the
// wrong folder fails rather than running something real.
#[cfg(unix)]
#[test]
fn a_program_under_the_source_folder_runs_from_there() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("stand-in-target").join("debug");
    std::fs::create_dir_all(&dir).unwrap();
    let program = dir.join("stand-in-xtask");
    std::fs::write(&program, "#!/bin/sh\necho \"ran with $*\"\n").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let step = Step {
        program: ["stand-in-target", "debug", "stand-in-xtask"]
            .iter()
            .collect(),
        args: vec!["--check".into()],
    };
    let log = t.path().join("update.log");
    let status = start(&step, None, t.path(), &log).unwrap().wait().unwrap();
    assert!(status.success());
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "ran with --check\n");
}

// Windows looks for a relative program from this copy's folder, not the
// one it starts in, so the source folder is put in front of it.
#[test]
fn a_program_of_more_than_one_part_is_in_the_source_folder() {
    let src = Path::new("/src");
    let xtask: PathBuf = ["target", "debug", "xtask"].iter().collect();
    assert_eq!(in_folder(src, &xtask), src.join(&xtask));
    assert_eq!(in_folder(src, Path::new("cargo")), PathBuf::from("cargo"));
    assert_eq!(
        in_folder(src, Path::new("/bin/sh")),
        PathBuf::from("/bin/sh")
    );
}
