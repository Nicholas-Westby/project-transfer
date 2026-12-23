//! The app's own types. Each says what it takes in words and lists values
//! that fit and values that don't, which a test holds it to.

use super::{checks, odd, path};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Line,
    Integer,
    Number,
    Boolean,
    Date,
    Email,
    Url,
    Ip,
    Name,
    Path,
    Json,
    /// One file the asking computer sends (`run_files`).
    File,
    /// Any number of them.
    Files,
}

pub struct Builtin {
    /// What a saved command and the control API call it. Never changes.
    pub id: &'static str,
    pub kind: Kind,
    /// What a menu calls it.
    pub name: &'static str,
    /// Finishes "must be", with an example where one helps.
    pub must_be: &'static str,
    /// The rule in full.
    pub accepts: &'static str,
    pub valid: &'static [&'static str],
    pub invalid: &'static [&'static str],
}

/// What an input without a type is: its id.
pub const TEXT: &str = "text";

/// In the order a menu lists them: the loosest first, the ones for a kind
/// of text last.
pub const BUILTINS: &[Builtin] = &[
    Builtin {
        id: TEXT,
        kind: Kind::Text,
        name: "Any text",
        must_be: "text",
        accepts: "Anything at all. It may be empty or have several lines.",
        valid: &["Fix the login page", "v2.4 (beta)"],
        invalid: &[],
    },
    Builtin {
        id: "line",
        kind: Kind::Line,
        name: "One line of text",
        must_be: "one line of text",
        accepts: "Text on one line, with something to read in it: not empty, and not only \
                  spaces.",
        valid: &["Fix the login page", "v2.4 (beta)"],
        invalid: &["", "first line\nsecond line"],
    },
    Builtin {
        id: "integer",
        kind: Kind::Integer,
        name: "Whole number",
        must_be: "a whole number, such as 42",
        accepts: "Digits only, up to 18 of them, with a minus sign in front for a number below \
                  zero. No zero in front that the number doesn't need: some programs read 010 \
                  as eight.",
        valid: &["42", "-7", "0"],
        invalid: &["4.5", "1,000", "1e3", "+5", "007", "ten"],
    },
    Builtin {
        id: "number",
        kind: Kind::Number,
        name: "Number",
        must_be: "a number, such as 3.14",
        accepts: "Digits, with a minus sign in front for a number below zero and a point before \
                  any decimals. Up to 18 digits on each side of the point, and no zero in front \
                  that the number doesn't need.",
        valid: &["3.14", "-0.5", "42"],
        invalid: &["1,5", ".5", "1e3", "01.5", "half"],
    },
    Builtin {
        id: "boolean",
        kind: Kind::Boolean,
        name: "True or false",
        must_be: "true or false",
        accepts: "The word true or the word false, in small letters.",
        valid: &["true", "false"],
        invalid: &["yes", "1", "True"],
    },
    Builtin {
        id: "date",
        kind: Kind::Date,
        name: "Date",
        must_be: "a date written as YYYY-MM-DD, such as 2026-03-09",
        accepts: "A day of the calendar written as YYYY-MM-DD: four digits for the year, two \
                  for the month and two for the day.",
        valid: &["2026-03-09", "2024-02-29"],
        invalid: &["2026-3-9", "09/03/2026", "2026-02-30", "tomorrow"],
    },
    Builtin {
        id: "email",
        kind: Kind::Email,
        name: "Email address",
        must_be: "an email address, such as ada@example.com",
        accepts: "One address: letters, digits and . _ % + - before the @, and after it a \
                  domain with a dot in it. No quotes, no name in front, no address in square \
                  brackets and no dash at the start.",
        valid: &["ada@example.com", "first.last+tag@mail.example.org"],
        invalid: &[
            "ada@example",
            "ada.example.com",
            "Ada <ada@example.com>",
            "a b@example.com",
        ],
    },
    Builtin {
        id: "url",
        kind: Kind::Url,
        name: "Web address",
        must_be: "a web address, such as https://example.com/docs",
        accepts: "A link that starts with http:// or https:// and names a site, without \
                  spaces and without a user name or password in it.",
        valid: &["https://example.com/docs?page=2", "http://localhost:8080"],
        invalid: &[
            "example.com",
            "ftp://example.com",
            "https://",
            "https://exa mple.com",
        ],
    },
    Builtin {
        id: "ip",
        kind: Kind::Ip,
        name: "IP address",
        must_be: "an IP address, such as 192.168.1.20",
        accepts: "One IPv4 or IPv6 address and nothing else: no port, no /24 after it, no square \
                  brackets around it and no network interface such as %en0. No number of an IPv4 \
                  address has a zero in front that it doesn't need: some programs read 010 as \
                  eight.",
        valid: &["192.168.1.20", "10.0.0.5", "fe80::1"],
        invalid: &[
            "192.168.1.20:8080",
            "10.0.0.0/8",
            "010.0.0.5",
            "192.168.1",
            "[fe80::1]",
            "localhost",
        ],
    },
    Builtin {
        id: "name",
        kind: Kind::Name,
        name: "Simple name",
        must_be: "a simple name, such as release-2.4",
        accepts: "Letters from a to z in either case, digits, dots, dashes and underscores, \
                  starting with a letter or a digit. No spaces.",
        valid: &["release-2.4", "my_branch", "v1.0.3"],
        invalid: &["my branch", "-rf", "feature/login", "$(whoami)"],
    },
    Builtin {
        id: "path",
        kind: Kind::Path,
        name: "Path in the project folder",
        must_be: "a path in the project folder, such as data/report.csv",
        accepts: "A file or folder under the folder the command runs in, written from that \
                  folder. It can't start at the top of a disk or at a home folder, step out \
                  with \"..\", or pass through a link that leads out of the folder. It can't \
                  start with a dash either, which a command could take for an option, and no \
                  name in it ends with a dot or a space. It doesn't have to be there yet.",
        valid: &["data/report.csv", "src", "./notes.txt"],
        invalid: &[
            "../secrets.txt",
            "/etc/hosts",
            "~/notes.txt",
            "data/../../x",
            "C:\\Users",
            "--force",
        ],
    },
    Builtin {
        id: "json",
        kind: Kind::Json,
        name: "JSON",
        must_be: "valid JSON, such as {\"name\": \"Ada\"}",
        accepts: "One JSON value: an object, a list, text in double quotes, a number, true, \
                  false or null. It may have several lines.",
        valid: &[
            "{\"name\": \"Ada\", \"tags\": [\"a\", \"b\"]}",
            "[1, 2, 3]",
            "\"text\"",
            "null",
        ],
        invalid: &["{name: \"Ada\"}", "{'name': 'Ada'}", "[1, 2,]", "hello"],
    },
    Builtin {
        id: "file",
        kind: Kind::File,
        name: "File",
        must_be: "the full path of a file on the computer that asks for the run, such as \
                  /home/me/pr.md",
        accepts: "One file from the computer that asks for the run, up to 1 GB, given by its \
                  full path there. Project Transfer sends a copy, and the command gets the \
                  copy's path. The copy is removed when the command ends.",
        valid: &["/home/me/notes/pr.md", "C:\\Users\\me\\pr.md"],
        invalid: &["pr.md", "~/notes/pr.md"],
    },
    Builtin {
        id: "files",
        kind: Kind::Files,
        name: "Files",
        must_be: "full paths of files on the computer that asks for the run, such as \
                  /home/me/shots/login.png",
        accepts: "Any number of files from the computer that asks for the run, up to 100 and \
                  1 GB in all, each given by its full path there. Project Transfer sends \
                  copies, and the command gets the path of a folder that holds them under \
                  their own names. The folder is removed when the command ends.",
        valid: &["/home/me/shots/login.png", "C:\\Users\\me\\shots\\home.png"],
        invalid: &["shots/login.png", "~/shots/login.png"],
    },
];

pub fn find(id: &str) -> Option<&'static Builtin> {
    BUILTINS.iter().find(|t| t.id == id)
}

impl Builtin {
    /// Whether a value may have line breaks, and so needs a box with room
    /// for them.
    pub fn several_lines(&self) -> bool {
        matches!(self.kind, Kind::Text | Kind::Json)
    }

    /// Whether `value` fits. `folder` is where the command runs, when this
    /// computer is the one that runs it: only there can a path be followed
    /// on disk. The error is what is wrong with the value in a sentence, or
    /// nothing when the rule itself says it all. It never repeats the
    /// value, which may be a secret.
    pub fn check(&self, value: &str, folder: Option<&Path>) -> Result<(), String> {
        let rule = |value: &str| self.rule(value, folder);
        rule(value).map_err(|why| match why.is_empty() {
            true => odd::reason(value, rule),
            false => why,
        })
    }

    /// The same without a look at what the value may seem to be.
    fn rule(&self, value: &str, folder: Option<&Path>) -> Result<(), String> {
        if self.kind == Kind::Text {
            return Ok(());
        }
        if let Some(why) = checks::no_answer(value) {
            return Err(why.into());
        }
        if !self.several_lines() && value.contains(checks::LINE_ENDS) {
            return Err("It has more than one line.".into());
        }
        let fits = match self.kind {
            Kind::Text => return Ok(()),
            Kind::Line => return checks::line(value),
            Kind::Path => return path::check(value, folder),
            Kind::Json => return checks::json(value),
            // Only its shape: the computer whose disk it is on says the rest.
            Kind::File | Kind::Files => return checks::full_path(value),
            Kind::Integer => checks::integer(value),
            Kind::Number => checks::number(value),
            Kind::Date => checks::date(value),
            Kind::Ip => checks::ip(value),
            Kind::Boolean => plain(value == "true" || value == "false"),
            Kind::Email => plain(checks::email(value)),
            Kind::Url => plain(checks::url(value)),
            Kind::Name => plain(checks::name(value)),
        };
        // The likeliest slip in a value that came from a file or a script.
        if fits.is_err() && value != value.trim() {
            return Err("It has a space at the start or the end.".into());
        }
        fits
    }
}

/// A rule with nothing to add when a value breaks it.
fn plain(fits: bool) -> Result<(), String> {
    if fits { Ok(()) } else { Err(String::new()) }
}

#[cfg(test)]
#[path = "builtin_tests.rs"]
mod tests;
