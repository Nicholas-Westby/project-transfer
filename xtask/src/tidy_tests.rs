use super::*;
use crate::{Task, parse_args};

fn lock_in(target: &Path, folder: &str) -> PathBuf {
    let folder = target.join(folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(LOCK), "").unwrap();
    folder
}

#[test]
fn every_folder_cargo_built_in_is_found() {
    let target = tempfile::tempdir().unwrap();
    for folder in ["debug", "release", "x86_64-pc-windows-msvc/debug"] {
        lock_in(target.path(), folder);
    }
    std::fs::create_dir(target.path().join("tmp")).unwrap();
    let found: Vec<_> = build_folders(target.path())
        .into_iter()
        .map(|b| (b.profile, b.system))
        .collect();
    let windows = Some("x86_64-pc-windows-msvc".to_string());
    let expected = [("dev", None), ("release", None), ("dev", windows)];
    assert_eq!(found, expected.map(|(p, s)| (p.to_string(), s)));
}

#[test]
fn a_build_under_way_keeps_its_files() {
    let target = tempfile::tempdir().unwrap();
    let debug = lock_in(target.path(), "debug");
    let builds = build_folders(target.path());
    check_idle(target.path(), &builds).unwrap();
    // Cargo shares this lock among its own builds.
    let build = File::open(debug.join(LOCK)).unwrap();
    build.lock_shared().unwrap();
    let refused = check_idle(target.path(), &builds).unwrap_err().to_string();
    assert!(refused.contains("cargo is building in"), "{refused}");
    build.unlock().unwrap();
    check_idle(target.path(), &builds).unwrap();
}

#[cfg(unix)]
#[test]
fn a_linked_build_directory_stops_tidy_before_it_clears_anything() {
    let target = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let debug = lock_in(target.path(), "debug");
    let builds = build_folders(target.path());
    for dir in [
        "deps",
        ".fingerprint",
        "incremental",
        "build",
        "build/project-transfer",
        "examples",
    ] {
        let path = debug.join(dir);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), &path).unwrap();
        let error = check_idle(target.path(), &builds).unwrap_err().to_string();
        assert!(error.contains(&path.display().to_string()), "{error}");
        std::fs::remove_file(path).unwrap();
    }
}

/// What is left under `dir` with this in its name.
fn named(dir: &Path, name: &str) -> Vec<PathBuf> {
    let (mut found, mut waiting) = (Vec::new(), vec![dir.to_path_buf()]);
    while let Some(dir) = waiting.pop() {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            if entry.file_name().to_string_lossy().contains(name) {
                found.push(entry.path());
            }
            if entry.file_type().unwrap().is_dir() {
                waiting.push(entry.path());
            }
        }
    }
    found
}

/// With a real cargo, as what it clears is for it to say.
#[test]
fn old_versions_and_renamed_tests_go_and_dependencies_stay() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let version = |v: &str| {
        let package =
            format!("[package]\nname = \"{PACKAGE}\"\nversion = \"{v}\"\nedition = \"2024\"");
        let dependency = "[dependencies]\nsome-dependency = { path = \"dependency\" }";
        write("Cargo.toml", &format!("{package}\n{dependency}\n"));
    };
    let cargo = |args: &[&str]| {
        let mut cargo = toolchain::cargo().command(root);
        cargo.args(args).args(["--quiet", "--offline"]);
        run_command(
            cargo
                .env("CARGO_TARGET_DIR", root.join("target"))
                .env("CARGO_INCREMENTAL", "1"),
        )
        .unwrap();
    };
    let dependency = "[package]\nname = \"some-dependency\"\nversion = \"1.0.0\"\n";
    write("dependency/Cargo.toml", dependency);
    write("dependency/src/lib.rs", "pub fn one() -> u32 { 1 }");
    write("src/lib.rs", "pub use some_dependency::one;");
    write("tests/old_name.rs", "");
    version("0.1.1");
    cargo(&["test", "--no-run"]);
    cargo(&["build", "--release"]);
    std::fs::rename(
        root.join("tests/old_name.rs"),
        root.join("tests/new_name.rs"),
    )
    .unwrap();
    version("0.1.2");
    cargo(&["test", "--no-run"]);

    let target = root.join("target");
    assert!(!named(&target, "old_name").is_empty());
    let unrelated = "target/debug/incremental/unrelated-00a1/session";
    write(unrelated, "another package");
    let builds = build_folders(&target);
    assert_eq!(builds.len(), 2);
    for folder in &builds {
        clear(root, &target, folder).unwrap();
    }
    for name in ["project_transfer", "old_name", "new_name"] {
        assert_eq!(named(&target, name), Vec::<PathBuf>::new());
    }
    assert!(!named(&target, "some_dependency").is_empty());
    assert_eq!(
        std::fs::read_to_string(root.join(unrelated)).unwrap(),
        "another package"
    );
}

#[test]
fn every_file_counts_towards_the_size() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("a/b")).unwrap();
    std::fs::write(dir.path().join("a/one"), [0; 300]).unwrap();
    std::fs::write(dir.path().join("a/b/two"), [0; 45]).unwrap();
    assert_eq!(size(dir.path()), 345);
    assert_eq!(size(&dir.path().join("none")), 0);
    assert_eq!(gigabytes(3 << 29), "1.5 GB");
}

/// The command in Claude Code's hook, which only a shell runs.
fn hook() -> String {
    let file = crate::repo_root().join(".claude/settings.json");
    let settings = std::fs::read_to_string(file).unwrap();
    let settings: serde_json::Value = serde_json::from_str(&settings).unwrap();
    let hook = &settings["hooks"]["PostToolUse"][0]["hooks"][0];
    hook["command"].as_str().unwrap().to_string()
}

#[test]
fn claude_codes_hook_names_a_command_there_is() {
    let hook = hook();
    let (_, rest) = hook.split_once("/target/debug/xtask ").unwrap();
    let command = rest.split(' ').next().unwrap().to_string();
    assert_eq!(parse_args(&[command]).unwrap(), Task::TidyReminder);
}

/// Claude Code shows a hook that fails after every command, and a fresh
/// clone has no xtask yet.
#[cfg(unix)]
#[test]
fn claude_codes_hook_says_nothing_before_xtask_is_built() {
    let clone = tempfile::tempdir().unwrap();
    let ran = std::process::Command::new("sh")
        .args(["-c", &hook()])
        .env("CLAUDE_PROJECT_DIR", clone.path())
        .output()
        .unwrap();
    assert!(ran.status.success());
    assert!(ran.stdout.is_empty() && ran.stderr.is_empty(), "{ran:?}");
}
