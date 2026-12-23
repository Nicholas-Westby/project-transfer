//! The web addresses in a note, which the window lists under its text for
//! a click to open. Another computer may have written the note, so an
//! address has to open the place it reads as: it is over where a browser
//! would read on in another way than a person does, one that names a host
//! other than the one it opens with is left out, and a host is listed as a
//! browser reads it.

use crate::proposals::{is_mark, shows_nothing};
use std::collections::HashSet;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
use url::Url;

/// The longest address listed, in bytes. Windows starts a browser with at
/// most 32,767 characters, and a byte of a letter outside ASCII is three.
const LONGEST: usize = 8 * 1024;

/// What a sentence, or the marks of a text's formatting, may put right
/// after an address. In the middle of one, each is a part of it.
const AFTER: [char; 12] = ['.', ',', ':', ';', '!', '?', '\'', '*', '_', '~', '(', '['];

/// What a browser takes for a dot in a host besides the plain one: full
/// stops of other scripts, and characters that look like one.
const DOTS: [char; 3] = ['\u{3002}', '\u{ff0e}', '\u{ff61}'];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// As the note has it, but for its host (`listed`).
    pub address: String,
    /// How many bytes of it go up to the end of its host and port.
    pub host: usize,
}

/// The addresses in `text` that a browser opens, each once, in the order
/// they first come.
pub fn links(text: &str) -> Vec<Link> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    // An address may hold another: what was read as one isn't read again.
    let mut past = 0;
    for (at, _) in text.match_indices("://") {
        let Some(start) = scheme(&text[..at]).filter(|start| *start >= past) else {
            continue;
        };
        let from = at + 3;
        let quoted = text[..start].ends_with('\'');
        let (host, end) = reach(&text[from..], quoted);
        past = from + end;
        let Some(host) = host else { continue };
        let address = text[start..past].trim_end_matches(AFTER);
        let (name, rest) = address.split_at((from + host - start).min(address.len()));
        let Some(url) = opens(address) else { continue };
        let name = listed(&name[from - start..], &url);
        let host = name.len();
        let address = name + rest;
        if seen.insert(address.clone()) {
            out.push(Link { address, host });
        }
    }
    out
}

/// The start of the address `url`, up to its host and port, which the note
/// has as `written`. A host in ASCII is the very one a browser opens, in
/// small letters: a capital i passes for a small l. A number is the address
/// it stands for. The rest keeps the letters it is written in, not the code
/// a browser makes of them.
fn listed(written: &str, url: &Url) -> String {
    let written = written.replace(DOTS, ".").to_ascii_lowercase();
    // A colon in brackets is a part of the host.
    let port = written
        .rfind(':')
        .filter(|at| !written[*at..].contains(']'));
    let (host, port) = written.split_at(port.unwrap_or(written.len()));
    let host = match url.host_str() {
        Some(opens) if host.is_ascii() => opens,
        _ => host,
    };
    format!("{}://{host}{port}", url.scheme())
}

/// Where the `http` or `https` that `before` ends with starts, if that is
/// a word of its own.
fn scheme(before: &str) -> Option<usize> {
    let start = ["https", "http"].iter().find_map(|s| {
        let start = before.len().checked_sub(s.len())?;
        let same = before.get(start..)?.eq_ignore_ascii_case(s);
        same.then_some(start)
    })?;
    // Text without spaces, as in Chinese, may have one right before it.
    let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.');
    (!before[..start].ends_with(word)).then_some(start)
}

/// Whether an address in a text goes on with `c`: letters and digits of
/// any script do, as people write them, and in ASCII all that a web
/// address may be made of.
fn goes_on(c: char) -> bool {
    match c.is_ascii() {
        true => c.is_ascii_graphic() && !"\"<>\\^`{|}".contains(c),
        false => (c.is_alphanumeric() && !shows_nothing(c)) || is_mark(c),
    }
}

/// Whether the `c` at `at` in `text` is a dot of a host there. After ASCII
/// it is the end of a sentence where letters of another script follow, as a
/// Chinese sentence does on an address.
fn dot(text: &str, at: usize, c: char) -> bool {
    let before = text[..at].chars().next_back();
    let after = text[at + c.len_utf8()..].chars().next();
    let within = |(a, b): (char, char)| {
        a.is_alphanumeric() && b.is_alphanumeric() && (b.is_ascii() || !a.is_ascii())
    };
    DOTS.contains(&c) && before.zip(after).is_some_and(within)
}

/// Whether what a host was read up to is only a part of it: a symbol, such
/// as a heart, which a browser takes in a host, and then a dot of it.
fn half(rest: &str) -> bool {
    let symbol =
        |c: char| !c.is_ascii() && c.general_category_group() == GeneralCategoryGroup::Symbol;
    // A picture may be several, joined by a character that doesn't show,
    // and another may say that it is one.
    let of_it = |c: char| matches!(c, '-' | '\u{200d}' | '\u{fe0e}' | '\u{fe0f}');
    let on = |c: char| symbol(c) || c.is_alphanumeric() || is_mark(c) || of_it(c);
    let name = rest.trim_start_matches(on);
    let name = name.strip_prefix(|c| c == '.' || DOTS.contains(&c));
    let more = name.and_then(|n| n.chars().next());
    rest.starts_with(symbol) && more.is_some_and(on)
}

/// How far the address that `text` starts with goes, from its host on, and
/// where its host ends; no host for one that is left out. `quoted` says
/// that it stands in single quotes, which an address can hold too.
fn reach(text: &str, quoted: bool) -> (Option<usize>, usize) {
    let slash = |c: char| matches!(c, '/' | '?' | '#');
    let all = |until: &dyn Fn(char) -> bool| text.find(until).unwrap_or(text.len());
    let over = |(at, c): &(usize, char)| slash(*c) || !(goes_on(*c) || dot(text, *at, *c));
    let end = text.char_indices().find(over);
    let authority = &text[..end.map_or(text.len(), |(at, _)| at)];
    let Some(host) = host(authority).filter(|_| !half(&text[authority.len()..])) else {
        return (None, all(&|c| !goes_on(c)));
    };
    if host < authority.len() {
        return (Some(host), host);
    }
    let mut open = Vec::new();
    for (i, c) in text[host..].char_indices() {
        let over = match c {
            '(' => {
                open.push(')');
                false
            }
            '[' => {
                open.push(']');
                false
            }
            // One that was opened before the address closes after it.
            ')' | ']' => open.pop() != Some(c),
            '\'' => quoted,
            ',' | ';' => next_is_another(&text[host + i + 1..]),
            c => !goes_on(c),
        };
        if over {
            return (Some(host), host + i);
        }
    }
    (Some(host), text.len())
}

/// Whether another address starts `text`, as in a list without spaces.
fn next_is_another(text: &str) -> bool {
    let starts = |s: &str| {
        text.get(..s.len())
            .is_some_and(|t| t.eq_ignore_ascii_case(s))
    };
    starts("http://") || starts("https://")
}

/// Where the host and port that `authority` starts with end, or None for
/// one that reads as another place than it opens: a browser takes what
/// comes before an `@` for a user's name and password, and reads a
/// letter written with a `%` as that letter.
fn host(authority: &str) -> Option<usize> {
    let name = |c: char| c.is_alphanumeric() || !c.is_ascii() || matches!(c, '-' | '.' | '_');
    let end = match authority.starts_with('[') {
        true => authority.find(']')? + 1,
        false => authority.find(|c| !name(c)).unwrap_or(authority.len()),
    };
    let rest = &authority[end..];
    if end == 0 || authority.contains('@') || rest.starts_with('%') {
        return None;
    }
    let digits = |port: &str| {
        port.find(|c: char| !c.is_ascii_digit())
            .unwrap_or(port.len())
    };
    match rest.strip_prefix(':').map(digits) {
        None | Some(0) => Some(end),
        Some(port) => Some(end + 1 + port),
    }
}

/// `address` by the rules of the library that hands it to a browser, if a
/// browser gets anywhere with it.
fn opens(address: &str) -> Option<Url> {
    let short = Some(address).filter(|a| a.len() <= LONGEST)?;
    let url = Url::parse(short).ok()?;
    let named = url.username().is_empty() && url.password().is_none();
    (url.has_host() && named).then_some(url)
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
