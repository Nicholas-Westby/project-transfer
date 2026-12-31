//! Reads the version out of what a program prints when it is asked for it.

/// The first version there: "2.51.0" of "git version 2.51.0.windows.1" is
/// given with all that belongs to it. What stands in brackets is about
/// something else, such as the package it came in.
pub fn version(text: &str) -> Option<String> {
    without_brackets(text).split_whitespace().find_map(number)
}

/// `word` from its first digit on, if that is a version: "v24.1.0",
/// "go1.25.1", "\"21.0.5\"". One with anything else in it is an address or
/// a path, which this report tells nobody.
fn number(word: &str) -> Option<String> {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric());
    let (start, _) = word.char_indices().find(|(_, c)| c.is_ascii_digit())?;
    let (before, from) = word.split_at(start);
    let fits = |c: char| c.is_ascii_alphanumeric() || "._+-~".contains(c);
    if !matches!(before, "" | "v" | "go") || from.len() > 60 || !from.chars().all(fits) {
        return None;
    }
    let mut parts = from.split('.');
    let digits = |p: Option<&str>| p.is_some_and(|p| p.starts_with(|c: char| c.is_ascii_digit()));
    (digits(parts.next()) && digits(parts.next())).then(|| from.to_string())
}

fn without_brackets(text: &str) -> String {
    let mut depth = 0u32;
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                out.push(' ');
            }
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// What `rustc -vV` says, with the system that it builds for: a computer
/// with two toolchains can have the one that nobody expects.
pub fn rust(text: &str) -> Option<String> {
    let after = |key: &str| text.lines().find_map(|l| l.strip_prefix(key));
    let version = after("release: ")
        .map(String::from)
        .or_else(|| version(text))?;
    Some(match after("host: ") {
        Some(host) => format!("{version} for {host}"),
        None => version,
    })
}

/// The versions in `dotnet --list-sdks`, without the folders they are in.
pub fn sdks(text: &str) -> Option<String> {
    let all: Vec<&str> = text
        .lines()
        .filter_map(|l| l.split_once(" ["))
        .map(|(version, _)| version)
        .collect();
    (!all.is_empty()).then(|| all.join(", "))
}

/// Swift's own version, before which a newer one names its driver's.
pub fn swift(text: &str) -> Option<String> {
    let (_, own) = text.split_once("Swift version ")?;
    version(own)
}

/// Which compiler answers to `cc`, and its version. One that isn't known
/// here goes without a name.
pub fn compiler(text: &str) -> Option<String> {
    let first = text.lines().next()?;
    let name = match first {
        _ if first.contains("Apple clang") => "Apple clang ",
        _ if first.contains("clang") => "clang ",
        // It says `cc` where it was called that, and always whose it is.
        _ if text.contains("Free Software Foundation") || first.contains("GCC") => "GCC ",
        _ => "",
    };
    Some(format!("{name}{}", version(first)?))
}

/// Docker's version, or that of Podman, which can go by its name.
pub fn docker(text: &str) -> Option<String> {
    let version = version(text)?;
    Some(match text.to_lowercase().contains("podman") {
        true => format!("Podman {version} under this name"),
        false => version,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_read_from_what_each_program_prints() {
        for (said, want) in [
            ("git version 2.51.0.windows.1\n", "2.51.0.windows.1"),
            ("git version 2.39.5 (Apple Git-154)\n", "2.39.5"),
            ("v24.1.0\n", "24.1.0"),
            ("11.3.0\n", "11.3.0"),
            (
                "deno 2.5.1 (stable, release, x86_64-pc-windows-msvc)\nv8 14.0.365.5-rusty\n",
                "2.5.1",
            ),
            ("cargo 1.99.0 (f61b7a1f3 2026-10-12)\n", "1.99.0"),
            ("go version go1.25.1 windows/amd64\n", "1.25.1"),
            ("Python 3.13.2\n", "3.13.2"),
            ("Python 3.14.0rc2\n", "3.14.0rc2"),
            ("openjdk version \"21.0.5\" 2024-10-15 LTS\n", "21.0.5"),
            ("java version \"1.8.0_431\"\n", "1.8.0_431"),
            (
                "ruby 3.3.5 (2024-09-03 revision ef084cc8f4) [x86_64-linux]\n",
                "3.3.5",
            ),
            (
                "PHP 8.3.6 (cli) (built: Mar 19 2025 10:08:38) (NTS)\n",
                "8.3.6",
            ),
            ("Docker version 28.0.1, build 068a01e\n", "28.0.1"),
            ("podman version 5.2.2\n", "5.2.2"),
            ("GNU Make 4.3\nBuilt for x86_64-pc-linux-gnu\n", "4.3"),
            ("cmake version 3.30.1\n", "3.30.1"),
            ("PowerShell 7.5.2\n", "7.5.2"),
            (
                "GNU bash, version 5.2.21(1)-release (x86_64-pc-linux-gnu)\n",
                "5.2.21",
            ),
            ("zsh 5.9 (x86_64-apple-darwin24.0)\n", "5.9"),
            ("fish, version 3.7.0\n", "3.7.0"),
            (
                "gh version 2.60.1 (2024-10-25)\nhttps://github.com/cli/cli\n",
                "2.60.1",
            ),
            ("uv 0.5.1 (f399a5271 2026-11-08)\n", "0.5.1"),
        ] {
            assert_eq!(version(said).as_deref(), Some(want), "{said}");
        }
        for none in [
            "",
            "command not found",
            "error 9009",
            "x86_64 only",
            "1",
            // Whatever else a tool puts there isn't for another computer.
            "7.5.2/home/ana/x",
            "\u{1b}[32m1.2.3\u{1b}[0m",
            &format!("1.2.{}", "3".repeat(80)),
        ] {
            assert_eq!(version(none), None, "{none}");
        }
        let said = "Using proxy 10.1.2.3:8080\ncmake version 3.30.1\n";
        assert_eq!(version(said).unwrap(), "3.30.1");
    }

    #[test]
    fn some_programs_say_more_than_their_version() {
        let said = "rustc 1.99.0 (abc 2026-10-12)\nbinary: rustc\nhost: aarch64-apple-darwin\n\
                    release: 1.99.0\nLLVM version: 22.1.0\n";
        assert_eq!(rust(said).unwrap(), "1.99.0 for aarch64-apple-darwin");
        assert_eq!(rust("rustc 1.70.0 (abc)\n").unwrap(), "1.70.0");
        let said = "8.0.404 [C:\\Program Files\\dotnet\\sdk]\n9.0.100 [C:\\Users\\Ana\\sdk]\n";
        assert_eq!(sdks(said).unwrap(), "8.0.404, 9.0.100");
        assert_eq!(sdks(""), None);
        let said = "swift-driver version: 1.127.14.1 Apple Swift version 6.2 (swiftlang-6.2.0)\n";
        assert_eq!(swift(said).unwrap(), "6.2");
        for (said, want) in [
            (
                "Apple clang version 17.0.0 (clang-1700.0.13.5)\n",
                "Apple clang 17.0.0",
            ),
            ("Ubuntu clang version 18.1.3 (1ubuntu1)\n", "clang 18.1.3"),
            (
                "cc (Ubuntu 13.2.0-23ubuntu4) 13.2.0\n\
                 Copyright (C) 2023 Free Software Foundation, Inc.\n",
                "GCC 13.2.0",
            ),
            (
                "gcc (GCC) 14.2.1 20240912 (Red Hat 14.2.1-3)\n",
                "GCC 14.2.1",
            ),
            ("tcc version 0.9.27 (x86_64 Linux)\n", "0.9.27"),
        ] {
            assert_eq!(compiler(said).as_deref(), Some(want), "{said}");
        }
        let said = "Docker version 28.0.1, build 068a01e\n";
        assert_eq!(docker(said).unwrap(), "28.0.1");
        let said = "podman version 5.2.2\n";
        assert_eq!(docker(said).unwrap(), "Podman 5.2.2 under this name");
    }
}
