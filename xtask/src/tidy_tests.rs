use super::*;
use crate::{Task, parse_args};

#[path = "tidy/idle_tests.rs"]
mod waited;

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
    waited::idle(target.path(), &builds).unwrap();
    // Cargo shares this lock among its own builds.
    let build = File::open(debug.join(LOCK)).unwrap();
    build.lock_shared().unwrap();
    let refused = check_idle(target.path(), &builds).unwrap_err().to_string();
    assert!(refused.contains("cargo is building in"), "{refused}");
    build.unlock().unwrap();
    waited::idle(target.path(), &builds).unwrap();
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
        let error = waited::idle(target.path(), &builds)
            .unwrap_err()
            .to_string();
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

/// A project of the app's name with one dependency, for a real cargo.
struct Project(tempfile::TempDir);

impl Project {
    fn new() -> Self {
        let project = Self(tempfile::tempdir().unwrap());
        let dependency = "[package]\nname = \"some-dependency\"\nversion = \"1.0.0\"\n";
        project.write("dependency/Cargo.toml", dependency);
        project.write("dependency/src/lib.rs", "pub fn one() -> u32 { 1 }");
        let lib = "pub use some_dependency::one;\n\
                   pub const VERSION: &str = env!(\"CARGO_PKG_VERSION\");";
        project.write("src/lib.rs", lib);
        project.version("0.1.1");
        project
    }

    fn root(&self) -> &Path {
        self.0.path()
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn version(&self, v: &str) {
        let package =
            format!("[package]\nname = \"{PACKAGE}\"\nversion = \"{v}\"\nedition = \"2024\"");
        let dependency = "[dependencies]\nsome-dependency = { path = \"dependency\" }";
        self.write("Cargo.toml", &format!("{package}\n{dependency}\n"));
    }

    /// What cargo said while it worked.
    fn cargo(&self, args: &[&str]) -> String {
        let mut cargo = toolchain::cargo().command(self.root());
        cargo.args(args).arg("--offline");
        cargo.env("CARGO_TARGET_DIR", self.root().join("target"));
        let ran = cargo.env("CARGO_INCREMENTAL", "1").output().unwrap();
        let said = String::from_utf8_lossy(&ran.stderr).into_owned();
        assert!(ran.status.success(), "{said}");
        said
    }
}

/// With a real cargo, as what it clears is for it to say.
#[test]
fn old_versions_and_renamed_tests_go_and_dependencies_stay() {
    let project = Project::new();
    let root = project.root();
    project.write("tests/old_name.rs", "");
    project.cargo(&["test", "--no-run"]);
    project.cargo(&["build", "--release"]);
    std::fs::rename(
        root.join("tests/old_name.rs"),
        root.join("tests/new_name.rs"),
    )
    .unwrap();
    project.version("0.1.2");
    project.cargo(&["test", "--no-run"]);

    let target = root.join("target");
    assert!(!named(&target, "old_name").is_empty());
    let unrelated = "target/debug/incremental/unrelated-00a1/session";
    project.write(unrelated, "another package");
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

/// With a real cargo, as only it knows what it would compile again. One that
/// keeps its builds in the newer way has all of them cleared.
#[test]
fn after_the_replaced_builds_go_nothing_is_compiled_again() {
    let project = Project::new();
    let root = project.root();
    project.write("tests/some_test.rs", "use project_transfer as _;");
    project.cargo(&["test", "--no-run"]);
    let target = root.join("target");
    let programs = || {
        // Cargo 1.100 keeps the executable under build/<package>/.../out
        // and may never create debug/deps.
        let mut found = named(&target.join("debug"), "some_test-");
        found.retain(|p| p.is_file() && p.extension().is_none_or(|e| e == "exe"));
        found
    };
    let first = programs();
    project.version("0.1.2");
    project.cargo(&["test", "--no-run"]);

    let builds = build_folders(&target);
    let workspace = Workspace::read(root).unwrap();
    let (cleared, whole) = clear_replaced(root, &target, &builds, &workspace).unwrap();
    let said = project.cargo(&["test", "--no-run"]);
    if whole.is_empty() {
        // The library, its tests and the test, each for the first version.
        assert_eq!(cleared.builds, 3);
        assert!(!said.contains("Compiling"), "{said}");
        assert_eq!((first.len(), programs().len()), (1, 1));
        assert!(!first[0].exists());
    } else {
        assert!(said.contains("Compiling project-transfer"), "{said}");
    }
    assert!(!said.contains("Compiling some-dependency"), "{said}");
}

/// The newer way as `older_cargo.rs` describes it, by hand.
#[test]
fn builds_kept_in_the_newer_way_are_known() {
    let target = tempfile::tempdir().unwrap();
    let packages = [PACKAGE.to_string(), "xtask".to_string()];
    for dir in [
        "build/project-transfer-00000000000000a1/out",
        "build/other/123/fingerprint",
        ".fingerprint/project-transfer-00000000000000a1",
    ] {
        std::fs::create_dir_all(target.path().join(dir)).unwrap();
    }
    assert!(!newer_layout(target.path(), &packages));
    std::fs::create_dir_all(target.path().join("build/xtask/123/fingerprint")).unwrap();
    assert!(newer_layout(target.path(), &packages));
}

#[test]
fn nothing_is_cleared_without_the_manifests() {
    let dir = tempfile::tempdir().unwrap();
    let kept = lock_in(dir.path(), "target/debug").join("deps/kept");
    std::fs::create_dir_all(&kept).unwrap();
    std::fs::write(dir.path().join("Cargo.toml"), "not a manifest").unwrap();
    let error = format!("{:#}", run(dir.path(), false).unwrap_err());
    assert!(error.contains("nothing was cleared"), "{error}");
    assert!(kept.exists());
}

#[test]
fn what_was_cleared_is_said() {
    let gb = |n: u64| n << 30;
    let nothing = said(&Cleared::default(), &[], gb(9), gb(9));
    assert!(nothing.starts_with("Nothing to clear"), "{nothing}");
    assert!(nothing.contains("`cargo xtask tidy --all`") && !nothing.contains('\n'));
    let some = Cleared {
        builds: 12,
        incremental: 1,
    };
    assert_eq!(
        said(&some, &[], gb(9), gb(4)),
        "Cleared 5.0 GB: 12 replaced builds and 1 incremental folder. target/ now takes up \
         4.0 GB. The builds in use were kept, so nothing has to be compiled again."
    );
    let whole = said(&some, &[Path::new("target/debug")], gb(9), gb(4));
    assert!(whole.contains("target/debug") && whole.contains("compiles the project again"));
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
