//! Keeps a build under development off this computer's own data when a
//! coding agent starts it. Cargo gives the library's tests the app's file
//! name in `target/debug/deps`, so an agent that means to run them can start
//! the app instead. It would open a window on the screen of whoever uses the
//! computer, with their projects and paired computers, or bring their own
//! copy of the app to the front.

use std::ffi::OsString;

/// Whether the installer built this copy, as `update::Updates` reads it.
/// It is known when the copy is compiled, so an installed one holds none of
/// this check, and an update opens it again whatever started the update.
const INSTALLED: bool = option_env!("PROJECT_TRANSFER_INSTALLED").is_some();

/// What a command has in its environment when Claude Code or Codex runs it.
const AGENTS: [&str; 4] = ["AI_AGENT", "CLAUDECODE", "CODEX_SANDBOX", "CODEX_THREAD_ID"];

/// Fails when an agent started this copy and nothing shows it meant to.
/// It reads the environment and nothing else, so it can come before the
/// data home is opened or its other copy asked for its window.
pub fn check() -> anyhow::Result<()> {
    match refusal(INSTALLED, |name| std::env::var_os(name)) {
        Some(why) => anyhow::bail!(why),
        None => Ok(()),
    }
}

/// What to say instead of starting, to an agent that started a build under
/// development with no data home of its own. One that names a home was
/// started on purpose, the way `DEVELOPMENT.md` shows.
fn refusal(installed: bool, var: impl Fn(&str) -> Option<OsString>) -> Option<String> {
    let named = |name: &str| var(name).is_some_and(|v| !v.is_empty());
    if installed || named("PROJECT_TRANSFER_HOME") {
        return None;
    }
    let agent = AGENTS.into_iter().find(|name| named(name))?;
    Some(format!(
        "Project Transfer did not start. This is a build under development that a coding \
         agent started ({agent} is set) with no data folder of its own, so it would open a \
         window with this computer's own projects and paired computers. To run the tests, \
         use `cargo test`, or the path that `cargo test --no-run` prints: the library's \
         tests have the app's file name in target/debug/deps. To try the app, work it \
         through the UI driver, or give it a data folder of its own in \
         PROJECT_TRANSFER_HOME, which opens a real window. DEVELOPMENT.md has both. If you \
         are a person in a shell that an agent started, unset {agent} first."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::Updates;

    fn with<'a>(set: &'a [&'a str]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| set.contains(&name).then(|| OsString::from("1"))
    }

    #[test]
    fn an_agent_starts_no_build_under_development_on_this_computers_own_data() {
        for agent in AGENTS {
            let said = refusal(false, with(&[agent])).unwrap();
            assert!(said.contains(&format!("{agent} is set")), "{said}");
            assert!(said.contains("`cargo test --no-run`"), "{said}");
            assert!(said.contains("PROJECT_TRANSFER_HOME"), "{said}");
        }
    }

    #[test]
    fn a_person_starts_it_as_ever() {
        assert_eq!(refusal(false, with(&[])), None);
        // A variable that is set to nothing names no agent.
        assert_eq!(refusal(false, |_| Some(OsString::new())), None);
    }

    #[test]
    fn a_copy_with_a_data_home_of_its_own_was_started_on_purpose() {
        let var = with(&["CLAUDECODE", "AI_AGENT", "PROJECT_TRANSFER_HOME"]);
        assert_eq!(refusal(false, var), None);
    }

    #[test]
    fn an_installed_copy_opens_whatever_started_it() {
        // An update builds the new copy and opens it from the environment
        // of whatever started the update, an agent's included.
        assert_eq!(refusal(true, with(&AGENTS)), None);
        for agent in AGENTS {
            assert_eq!(refusal(true, with(&[agent])), None);
        }
        // The one mark says both: the copies that update themselves are
        // the copies this leaves alone.
        let updates_itself = !matches!(Updates::for_this_copy(), Updates::Off);
        assert_eq!(updates_itself, INSTALLED);
    }
}
