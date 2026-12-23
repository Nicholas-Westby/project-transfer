//! What a request asks after the `?` of its path. A route that reads one
//! turns away every other name: answered as if it weren't there, a
//! misspelt one would get a list of something else.

use super::http::Reply;

/// The value `query` gives for `name`, the only one it may give. None for
/// a path without any.
pub fn only(query: &str, name: &str) -> Result<Option<String>, Reply> {
    let mut found = None;
    for part in query.split('&').filter(|p| !p.is_empty()) {
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        let (Some(key), Some(value)) = (decoded(key), decoded(value)) else {
            return Err(Reply::error(
                400,
                format!(
                    "`{part}` isn't percent-encoded UTF-8. With curl, use -G and \
                     --data-urlencode \"{name}=…\"."
                ),
            ));
        };
        if key != name {
            return Err(Reply::error(
                400,
                format!("This path takes only \"{name}\" after its ?, not `{key}`."),
            ));
        }
        if value.trim().is_empty() {
            return Err(Reply::error(
                400,
                format!("Give a name or id for \"{name}\" after the ?."),
            ));
        }
        if found.replace(value).is_some() {
            return Err(Reply::error(
                400,
                format!("Give \"{name}\" once after the ?."),
            ));
        }
    }
    Ok(found)
}

/// `text` with each `%` and two digits made the byte they stand for, and
/// a `+` the space that forms write as one. None where that isn't text.
fn decoded(text: &str) -> Option<String> {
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
    String::from_utf8(out).ok()
}

#[cfg(test)]
#[path = "query_tests.rs"]
mod tests;
