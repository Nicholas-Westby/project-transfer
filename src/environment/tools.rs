//! The development tools that are asked for their versions, all at once.

use super::ask::{Answer, ask, at_once};
use super::on_path::{leads_away, on_path};
use super::{Fact, fact, read};
use std::path::Path;
use std::time::Instant;

/// A tool, by the names of the programs that can be it.
pub struct Tool {
    pub name: &'static str,
    /// What to run, in the order to try.
    pub asks: &'static [(&'static str, &'static [&'static str])],
    pub read: fn(&str) -> Option<String>,
}

const fn tool(
    name: &'static str,
    asks: &'static [(&'static str, &'static [&'static str])],
) -> Tool {
    Tool {
        name,
        asks,
        read: read::version,
    }
}

const fn read_by(tool: Tool, read: fn(&str) -> Option<String>) -> Tool {
    Tool { read, ..tool }
}

const VERSION: &[&str] = &["--version"];

pub const C_COMPILER: &str = "C compiler";

/// In the order they show. Each only says its version: none reads a
/// project or starts a service.
const TOOLS: &[Tool] = &[
    tool("Git", &[("git", VERSION)]),
    tool("Node", &[("node", VERSION)]),
    tool("npm", &[("npm", VERSION)]),
    tool("pnpm", &[("pnpm", VERSION)]),
    tool("Yarn", &[("yarn", VERSION)]),
    tool("Bun", &[("bun", VERSION)]),
    tool("Deno", &[("deno", VERSION)]),
    read_by(tool("Rust", &[("rustc", &["-vV"])]), read::rust),
    tool("Cargo", &[("cargo", VERSION)]),
    tool("Go", &[("go", &["version"])]),
    tool("Python", PYTHON),
    tool("uv", &[("uv", VERSION)]),
    tool("Java", &[("java", &["-version"])]),
    read_by(
        tool(".NET SDK", &[("dotnet", &["--list-sdks"])]),
        read::sdks,
    ),
    tool("Ruby", &[("ruby", VERSION)]),
    tool("PHP", &[("php", VERSION)]),
    read_by(tool("Swift", &[("swiftc", VERSION)]), read::swift),
    read_by(tool(C_COMPILER, CC), read::compiler),
    tool("Make", &[("make", VERSION)]),
    tool("CMake", &[("cmake", VERSION)]),
    tool("Ninja", &[("ninja", VERSION)]),
    read_by(tool("Docker", &[("docker", VERSION)]), read::docker),
    tool("Podman", &[("podman", VERSION)]),
    tool("GitHub CLI", &[("gh", VERSION)]),
];

/// Windows has `python` and its launcher, and most others only `python3`.
const PYTHON: &[(&str, &[&str])] = match cfg!(windows) {
    true => &[("python", VERSION), ("py", VERSION), ("python3", VERSION)],
    false => &[("python3", VERSION), ("python", VERSION)],
};

const CC: &[(&str, &[&str])] = &[("cc", VERSION), ("gcc", VERSION), ("clang", VERSION)];

#[derive(Default)]
pub struct Tools {
    pub found: Vec<Fact>,
    pub missing: Vec<&'static str>,
}

/// Asks every tool until `by`.
pub fn all(by: Instant) -> Tools {
    let mut all = Tools::default();
    // Beside the others: after one that is late it would have no time left.
    #[cfg(windows)]
    let beside = super::begin(move || super::windows::build_tools(by));
    for (tool, said) in TOOLS.iter().zip(versions(TOOLS, by)) {
        match said {
            Some(said) => all.found.push(fact(tool.name, said)),
            None => all.missing.push(tool.name),
        }
    }
    #[cfg(windows)]
    super::windows::with_build_tools(&mut all, beside.until(by + super::LONGER / 2));
    #[cfg(target_os = "macos")]
    all.found.extend(super::macos_tools::xcode());
    all
}

/// What each of `tools` says, asked at once. None for one that isn't there.
pub fn versions(tools: &'static [Tool], by: Instant) -> Vec<Option<String>> {
    let said = at_once(tools, by + super::LONGER / 2, move |t| version(t, by));
    let unknown = || Some(format!("not known, {}", super::UNKNOWN));
    said.into_iter()
        .map(|s| s.unwrap_or_else(unknown))
        .collect()
}

fn version(tool: &Tool, by: Instant) -> Option<String> {
    let mut failed = None;
    for (n, (name, args)) in tool.asks.iter().enumerate() {
        // The first there is what a script gets by this name.
        let Some(program) = on_path(name).into_iter().next() else {
            continue;
        };
        if leads_away(&program) {
            return Some("there, but on the network, so it was not asked".into());
        }
        let Some(said) = said(&program, args, tool.read, by) else {
            continue;
        };
        if said == FAILED {
            failed.get_or_insert(said);
            continue;
        }
        // By which name, where it isn't the one that anybody would try.
        return Some(match n {
            0 => said,
            _ => format!("{said} as {name}"),
        });
    }
    failed
}

const FAILED: &str = "there, but it failed when it was asked";

/// The version that `program` tells of itself, or why there is none to give.
pub fn said(
    program: &Path,
    args: &[&str],
    read: fn(&str) -> Option<String>,
    by: Instant,
) -> Option<String> {
    Some(match ask(program, args, by) {
        Answer::Said(text) => read(&text).unwrap_or_else(|| "a version it doesn't say".into()),
        Answer::Late => "there, but it did not answer in time".into(),
        Answer::Failed => FAILED.into(),
        Answer::None => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn each_tool_is_there_once_and_has_something_to_ask() {
        let mut names = HashSet::new();
        for t in TOOLS {
            assert!(names.insert(t.name), "{} twice", t.name);
            assert!(!t.asks.is_empty(), "{}", t.name);
        }
    }

    /// One that isn't known as that would be started, and can open a window.
    #[cfg(target_os = "macos")]
    #[test]
    fn each_stand_in_among_them_is_known() {
        use super::super::macos_tools::STAND_INS;
        use std::os::unix::fs::MetadataExt;
        // All of them are one file with many names.
        let file = |name: &str| {
            let there = Path::new("/usr/bin").join(name).metadata().ok()?;
            Some((there.dev(), there.ino()))
        };
        let one = file("git").expect("Apple's stand-in for git");
        let names = TOOLS.iter().flat_map(|t| t.asks).map(|(name, _)| *name);
        let found: Vec<&str> = names.filter(|n| file(n) == Some(one)).collect();
        assert!(found.len() > 3, "{found:?}");
        for name in found {
            assert!(STAND_INS.contains(&name), "{name}");
        }
    }
}
