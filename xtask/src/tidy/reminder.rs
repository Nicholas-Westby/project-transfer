//! What Claude Code's hook (`.claude/settings.json`) runs after a terminal
//! command: now and then it measures target/ and, when that has grown big,
//! tells Claude about `cargo xtask tidy`. It clears nothing and starts
//! nothing, as cargo could wait for a build.

use super::{gigabytes, size};
use std::path::Path;
use std::time::Duration;

/// One full set of builds with a release build beside it comes to 11 GB,
/// and each version tested after it adds about 5.
const LIMIT: u64 = 18 << 30;

/// How long after one look the next may come, in whichever session.
const EVERY: Duration = Duration::from_secs(10 * 60);

pub fn run(target: &Path) {
    if let Some(note) = note(target, LIMIT) {
        println!("{note}");
    }
}

/// What to print when it is time to look and `target` holds more than
/// `limit`, in the form Claude Code reads.
fn note(target: &Path, limit: u64) -> Option<String> {
    if !due(target) {
        return None;
    }
    let size = size(target);
    (size > limit).then(|| {
        serde_json::json!({
            "hookSpecificOutput": {
                "hookEventName": "PostToolUse",
                "additionalContext": format!(
                    "target/ holds {}, more than the {} this project aims for. `cargo xtask \
                     tidy` clears this project's builds that later ones have replaced and keeps \
                     the ones in use, so nothing has to be compiled again. If target/ is still \
                     too big after that, `cargo xtask tidy --all` clears the ones in use too, and \
                     the next build compiles this project again but not its dependencies. Neither \
                     does anything while something is building or running from target/. Whether \
                     and when to run one is up to you: between two tasks is a good moment, and \
                     leaving it for later is fine.",
                    gigabytes(size),
                    gigabytes(limit)
                ),
            }
        })
        .to_string()
    })
}

/// Whether it is time to look. Sessions share the file that says when one
/// last did, which is written first so that two don't look at once. Where
/// it can't be written, such as with no target/ yet, it is never time.
fn due(target: &Path) -> bool {
    let last = target.join(".tidy-reminder");
    let recent = last
        .metadata()
        .and_then(|m| m.modified())
        .is_ok_and(|at| at.elapsed().is_ok_and(|ago| ago < EVERY));
    !recent && std::fs::write(&last, "target/ was last measured when this was written\n").is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    fn big_target() -> tempfile::TempDir {
        let target = tempfile::tempdir().unwrap();
        std::fs::create_dir(target.path().join("debug")).unwrap();
        std::fs::write(target.path().join("debug/program"), [0; 5000]).unwrap();
        target
    }

    #[test]
    fn a_big_target_is_mentioned_once_in_a_while() {
        let target = big_target();
        let said = note(target.path(), 4000).unwrap();
        let said: serde_json::Value = serde_json::from_str(&said).unwrap();
        let said = &said["hookSpecificOutput"];
        assert_eq!(said["hookEventName"], "PostToolUse");
        let text = said["additionalContext"].as_str().unwrap();
        for command in ["`cargo xtask tidy`", "`cargo xtask tidy --all`"] {
            assert!(text.contains(command), "{text}");
        }
        assert_eq!(note(target.path(), 4000), None);

        let last = target.path().join(".tidy-reminder");
        let before = SystemTime::now() - EVERY - Duration::from_secs(1);
        let file = std::fs::File::options().append(true).open(last).unwrap();
        file.set_modified(before).unwrap();
        assert!(note(target.path(), 4000).is_some());
    }

    #[test]
    fn a_small_or_missing_target_is_not() {
        let target = big_target();
        assert_eq!(note(target.path(), 1 << 20), None);
        assert_eq!(note(&target.path().join("none"), 0), None);
    }
}
