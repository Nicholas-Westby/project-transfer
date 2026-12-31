use super::super::testing::program;
use super::*;

fn soon(seconds: u64) -> Instant {
    Instant::now() + Duration::from_secs(seconds)
}

#[test]
fn it_hears_what_a_program_prints_on_either_side() {
    let dir = tempfile::tempdir().unwrap();
    let tool = program(dir.path(), "tool", "echo tool 1.2.3\necho also this >&2");
    let Answer::Said(said) = ask(&tool, &["--version"], soon(60)) else {
        panic!("it said nothing");
    };
    let said: Vec<_> = said
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    assert_eq!(said, ["tool 1.2.3", "also this"]);
}

/// A version manager's stand-in says so where nothing is behind it, and a
/// tool that is there but broken is no missing one.
#[test]
fn one_that_fails_is_told_from_one_that_is_not_there() {
    let dir = tempfile::tempdir().unwrap();
    let ending = |name: &str, code: i32| {
        let end = match cfg!(windows) {
            true => format!("exit /b {code}"),
            false => format!("exit {code}"),
        };
        let tool = program(dir.path(), name, &format!("echo tool 1.2.3\n{end}"));
        ask(&tool, &[], soon(60))
    };
    assert_eq!(ending("broken", 3), Answer::Failed);
    let none = if cfg!(windows) { 9009 } else { 127 };
    assert_eq!(ending("stands-in", none), Answer::None);
    assert_eq!(ask(&dir.path().join("gone"), &[], soon(60)), Answer::None);
}

/// What each name in `QUIET` and `OPTIONS` holds for a program.
fn hears(var: &str, set: &[(&str, &str)]) -> String {
    let dir = tempfile::tempdir().unwrap();
    let say = match cfg!(windows) {
        true => format!("echo [%{var}%]"),
        false => format!("echo \"[${var}]\""),
    };
    let mut command = Command::new(program(dir.path(), "tool", &say));
    command.envs(set.iter().copied());
    let said = quiet(&mut command).output().unwrap();
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

#[test]
fn a_program_is_told_to_fetch_nothing_and_to_tell_nobody() {
    for (var, value) in [
        ("GH_TELEMETRY", "0"),
        ("PYTHON_MANAGER_AUTOMATIC_INSTALL", "false"),
        ("pnpm_config_pm_on_fail", "ignore"),
    ] {
        // Over what its user set.
        assert_eq!(hears(var, &[(var, "other")]), format!("[{value}]"));
    }
}

/// Java repeats them before its version, which one of them can look like.
#[test]
fn a_program_hears_of_no_options_that_go_for_each_run_of_it() {
    // An empty variable shows as its name in `cmd`.
    let none = |var: &str| match cfg!(windows) {
        true => format!("[%{var}%]"),
        false => "[]".to_string(),
    };
    for (var, value) in [
        ("JAVA_TOOL_OPTIONS", "-Dplot=1.2.3"),
        ("NODE_OPTIONS", "--inspect-brk"),
    ] {
        let heard = hears(var, &[(var, value)]);
        assert!(heard == none(var) || heard == "[]", "{heard}");
    }
}

#[test]
fn it_waits_for_none_that_takes_too_long() {
    let dir = tempfile::tempdir().unwrap();
    // On Windows what waits is a program of its own, which outlives the one
    // that is ended, with its ends of the pipes.
    let wait = match cfg!(windows) {
        true => "ping -n 20 127.0.0.1",
        false => "sleep 20",
    };
    let tool = program(dir.path(), "slow", wait);
    let began = Instant::now();
    assert_eq!(
        ask(&tool, &[], Instant::now() + Duration::from_millis(300)),
        Answer::Late
    );
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "{:?}",
        began.elapsed()
    );
}

#[test]
fn all_are_asked_at_once_and_answer_in_their_order() {
    let all = [3u64, 1, 2];
    let began = Instant::now();
    let said = at_once(all, soon(60), |n| {
        std::thread::sleep(Duration::from_millis(n * 100));
        assert_ne!(n, 1, "this one breaks down");
        n * 2
    });
    assert_eq!(said, [Some(6), None, Some(4)]);
    // Together they would take 600.
    assert!(began.elapsed() < Duration::from_millis(550));
}

#[test]
fn one_that_hangs_takes_no_other_along() {
    let said = at_once([0u64, 20, 0], soon(2), |n| {
        std::thread::sleep(Duration::from_secs(n));
        n
    });
    assert_eq!(said, [Some(0), None, Some(0)]);
}
