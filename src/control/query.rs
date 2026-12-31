//! What a request asks after the `?` of its path. A route turns away every
//! name that it doesn't read: answered as if it weren't there, a misspelt
//! one would get a list of something else.

use super::http::Reply;

/// Asks for the short form of an answer. It needs no value.
pub const BRIEF: &str = "brief";

/// What a route read after its `?`.
#[derive(Debug, Default, PartialEq)]
pub struct Query(Vec<(&'static str, String)>);

impl Query {
    /// `query`, in which each of `takes` may stand once.
    pub fn read(query: &str, takes: &[&'static str]) -> Result<Query, Reply> {
        let mut found = Query::default();
        for part in query.split('&').filter(|p| !p.is_empty()) {
            let (name, value) = part_of(part, takes).map_err(|why| Reply::error(400, why))?;
            if found.get(name).is_some() {
                let why = format!("Give \"{name}\" once after the ?.");
                return Err(Reply::error(400, why));
            }
            found.0.push((name, value));
        }
        Ok(found)
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        let mut all = self.0.iter();
        all.find(|(n, _)| *n == name).map(|(_, v)| v.as_str())
    }

    pub fn brief(&self) -> bool {
        self.get(BRIEF) == Some("true")
    }
}

/// One `name=value`, or what is wrong with it.
fn part_of(part: &str, takes: &[&'static str]) -> Result<(&'static str, String), String> {
    let (key, value) = part.split_once('=').unwrap_or((part, ""));
    let known = takes.iter().find(|n| **n == key).or(takes.first());
    let name = known.copied().unwrap_or("name");
    let (Some(key), Some(value)) = (decoded(key), decoded(value)) else {
        return Err(format!(
            "`{part}` isn't percent-encoded. With curl, use -G and --data-urlencode \"{name}=…\"."
        ));
    };
    let (Ok(key), Ok(value)) = (String::from_utf8(key), String::from_utf8(value)) else {
        // What curl gets there comes in the code page of the system.
        return Err(format!(
            "`{part}` isn't UTF-8, as Git Bash on Windows changes letters such as ö on a command \
             line. Give an id, or write the name to a file and use --data-urlencode \
             \"{name}@<path>\"."
        ));
    };
    let Some(name) = takes.iter().find(|n| **n == key) else {
        return Err(format!(
            "This path takes only {} after its ?, not `{key}`.",
            all_of(takes)
        ));
    };
    if *name == BRIEF {
        return match value.trim() {
            "" | "true" | "1" => Ok((name, "true".into())),
            "false" | "0" => Ok((name, "false".into())),
            _ => Err("Write `brief` after the ? without a value.".into()),
        };
    }
    if value.trim().is_empty() {
        return Err(format!("Say which one for \"{name}\" after the ?."));
    }
    Ok((name, value))
}

/// `"a"`, `"a" and "b"` or `"a", "b" and "c"`.
fn all_of(names: &[&str]) -> String {
    let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    match quoted.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => quoted.concat(),
    }
}

/// `text` with each `%` and two digits made the byte they stand for, and
/// a `+` the space that forms write as one. None where a `%` stands alone.
fn decoded(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, after @ ..] = rest {
        rest = after;
        out.push(match first {
            b'+' => b' ',
            b'%' => {
                let (digits, after) = rest.split_at_checked(2)?;
                rest = after;
                let hex = |b: u8| char::from(b).to_digit(16);
                u8::try_from(hex(digits[0])? * 16 + hex(digits[1])?).ok()?
            }
            other => *other,
        });
    }
    Some(out)
}

#[cfg(test)]
#[path = "query_tests.rs"]
mod tests;
