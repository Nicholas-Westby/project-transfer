//! The rules of the app's own types that need more than a line. Each is
//! narrower than what the wider world allows on purpose: a value that fits
//! is one a script can use without a second look.

use std::net::{IpAddr, Ipv4Addr};

fn generic() -> Result<(), String> {
    Err(String::new())
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// What ends a line somewhere. A program that reads a value line by line
/// may split on any of them, so a value of one line has none.
pub(super) const LINE_ENDS: [char; 7] = [
    '\n', '\r', '\u{0B}', '\u{0C}', '\u{85}', '\u{2028}', '\u{2029}',
];

/// The lines of a value, whatever ends them. A line end after the last
/// line starts no line of its own.
pub(super) fn lines(value: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut rest = value;
    while let Some(at) = rest.find(LINE_ENDS) {
        lines.push(&rest[..at]);
        let end = match rest[at..].starts_with("\r\n") {
            true => 2,
            false => rest[at..].chars().next().map_or(1, char::len_utf8),
        };
        rest = &rest[at + end..];
    }
    if !rest.is_empty() {
        lines.push(rest);
    }
    lines
}

/// Why `value` is no answer, for a type that takes no empty value.
pub(super) fn no_answer(value: &str) -> Option<&'static str> {
    if value.is_empty() {
        return Some("It is empty.");
    }
    crate::proposals::blank(value).then_some("It has nothing to read in it.")
}

/// Text that shows: no control characters, such as the one that ends a
/// value for most programs. Characters that only shape the text around
/// them stay: some languages and emoji are written with them.
pub(super) fn line(v: &str) -> Result<(), String> {
    if v.chars().any(|c| c.is_control() && c != '\t') {
        return Err("It has a character that can't be shown.".into());
    }
    Ok(())
}

/// A shell's arithmetic reads 010 as eight and stops at 08.
const ZERO_IN_FRONT: &str =
    "It starts with a zero it doesn't need, which some programs read as a number in base 8.";

fn padded(digits: &str) -> bool {
    digits.len() > 1 && digits.starts_with('0')
}

/// Eighteen digits always fit in 64 bits, which is what most programs
/// read a whole number into.
const MAX_DIGITS: usize = 18;

pub(super) fn integer(v: &str) -> Result<(), String> {
    let number = v.strip_prefix('-').unwrap_or(v);
    if !digits(number) {
        return generic();
    }
    if padded(number) {
        return Err(ZERO_IN_FRONT.into());
    }
    if number.len() > MAX_DIGITS {
        return Err("It has more than 18 digits.".into());
    }
    Ok(())
}

pub(super) fn number(v: &str) -> Result<(), String> {
    let number = v.strip_prefix('-').unwrap_or(v);
    let (whole, decimals) = match number.split_once('.') {
        Some((w, d)) => (w, Some(d)),
        None => (number, None),
    };
    if !digits(whole) || decimals.is_some_and(|d| !digits(d)) {
        return generic();
    }
    if padded(whole) {
        return Err(ZERO_IN_FRONT.into());
    }
    if whole.len() > MAX_DIGITS || decimals.is_some_and(|d| d.len() > MAX_DIGITS) {
        return Err("It has more than 18 digits on one side of the point.".into());
    }
    Ok(())
}

pub(super) fn date(v: &str) -> Result<(), String> {
    let b = v.as_bytes();
    let shaped = b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && [&v[..4], &v[5..7], &v[8..]].into_iter().all(digits);
    if !shaped {
        return generic();
    }
    let part = |range: std::ops::Range<usize>| v[range].parse::<u32>().unwrap_or(0);
    let (year, month, day) = (part(0..4), part(5..7), part(8..10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    if day == 0 || day > days {
        return Err("There is no such day.".into());
    }
    Ok(())
}

/// One address of the everyday kind. Quoted names, comments and addresses
/// in square brackets are all left out: scripts rarely handle them. So is
/// one that starts with a dash, which a command could take for an option.
pub(super) fn email(v: &str) -> bool {
    let Some((local, domain)) = v.split_once('@') else {
        return false;
    };
    let local_ok = (1..=64).contains(&local.len())
        && local
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._%+-".contains(&b))
        && !local.starts_with(['.', '-'])
        && !local.ends_with('.')
        && !local.contains("..");
    let labels: Vec<&str> = domain.split('.').collect();
    let top = labels.last().copied().unwrap_or_default();
    local_ok
        && v.len() <= 254
        && labels.len() >= 2
        && labels.iter().all(|l| label(l))
        && top.len() >= 2
        && top.bytes().all(|b| b.is_ascii_alphabetic())
}

/// One part of a domain name between its dots.
fn label(l: &str) -> bool {
    (1..=63).contains(&l.len())
        && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !l.starts_with('-')
        && !l.ends_with('-')
}

/// A link a browser would open: http or https, then a site. A user name
/// in front of the site is refused, since it makes a link read as one
/// site while leading to another.
pub(super) fn url(v: &str) -> bool {
    let rest = ["http://", "https://"].into_iter().find_map(|scheme| {
        let (start, rest) = v.split_at_checked(scheme.len())?;
        start.eq_ignore_ascii_case(scheme).then_some(rest)
    });
    let Some(rest) = rest else {
        return false;
    };
    if v.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let site = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let (host, port) = match site.strip_prefix('[') {
        // An IPv6 address, whose colons are not a port's.
        Some(inside) => {
            let Some((address, after)) = inside.split_once(']') else {
                return false;
            };
            let ok = !address.is_empty()
                && address
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() || b == b':' || b == b'.');
            if !ok {
                return false;
            }
            match after.strip_prefix(':') {
                Some(port) => (None, Some(port)),
                None if after.is_empty() => (None, None),
                None => return false,
            }
        }
        None => match site.split_once(':') {
            Some((host, port)) => (Some(host), Some(port)),
            None => (Some(site), None),
        },
    };
    host.is_none_or(|h| h.split('.').all(label))
        && port.is_none_or(|p| digits(p) && p.len() <= 5 && p.parse::<u16>().is_ok())
}

/// One address of either version as std reads it, which takes less than
/// many programs do: to some `10.1` is an address, and 010.0.0.5 another
/// one than it looks. Any address will do, as the app connects to nothing
/// with it.
pub(super) fn ip(v: &str) -> Result<(), String> {
    let address = |s: &str| s.parse::<IpAddr>().is_ok();
    if address(v) {
        return Ok(());
    }
    let before = |end: char| v.split_once(end).map(|(address, _)| address);
    let why = if v.starts_with('[') {
        "It has square brackets around it: leave them out, and a port with them."
    } else if before('/').is_some_and(address) {
        "It has a slash after the address, which makes it a whole network: leave out the slash \
         and what follows it."
    } else if before('%').is_some_and(address) {
        "It names a network interface after the address: leave out the percent sign and what \
         follows it."
    } else if before(':').is_some_and(|v4| v4.parse::<Ipv4Addr>().is_ok()) {
        "It has a port after the address: leave the port out."
    } else {
        match v.rsplit_once(':') {
            // An IPv6 address can end in one of the older kind.
            Some((_, end)) if end.contains('.') => four_numbers(end),
            Some(_) => "",
            None => four_numbers(v),
        }
    };
    Err(why.into())
}

/// What is wrong with `v`, which is no IPv4 address, if it is written as
/// one: numbers with dots between them.
fn four_numbers(v: &str) -> &'static str {
    let numbers: Vec<&str> = v.split('.').collect();
    if !numbers.iter().all(|n| digits(n)) {
        return "";
    }
    if numbers.len() != 4 {
        return "An IPv4 address has four numbers with dots between them.";
    }
    if numbers.iter().any(|n| padded(n)) {
        return "One of its numbers starts with a zero it doesn't need, which some programs read \
                as a number in base 8.";
    }
    match numbers.iter().any(|n| n.parse::<u8>().is_err()) {
        true => "One of its numbers is over 255.",
        false => "",
    }
}

/// Safe to hand to a program as it is: it can't be taken for an option,
/// a path or anything a shell reads.
pub(super) fn name(v: &str) -> bool {
    v.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && v.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
}

pub(super) fn json(v: &str) -> Result<(), String> {
    // The parser's words name a place, never what is written there.
    serde_json::from_str::<serde::de::IgnoredAny>(v)
        .map(|_| ())
        .map_err(|e| format!("The first problem: {e}."))
}

#[cfg(test)]
#[path = "checks_tests.rs"]
mod tests;

/// A path from the top of a disk, as Unix or Windows writes one.
pub(super) fn full_path(value: &str) -> Result<(), String> {
    let b = value.as_bytes();
    let drive = b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && b"/\\".contains(&b[2]);
    match value.starts_with('/') || value.starts_with("\\\\") || drive {
        true => Ok(()),
        false => Err("It isn't a full path: give it from the top of the disk.".into()),
    }
}
