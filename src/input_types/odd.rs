//! Why a value that looks right is refused all the same: a character in it
//! only looks like the plain one its type takes, or doesn't show at all.
//! An input method for Japanese types full-width digits, a web page has
//! dashes that are no minus sign, and pasted text brings characters nobody
//! sees. Whoever gave the value reads just what the type asks for, so the
//! rule alone would seem wrong to them. So it would of a dot at the end:
//! the rule closes with an example, and its full stop comes right after.

use crate::code_page::{named, plain as sign};
use crate::proposals::{shows_nothing, taken_for};

const DIGITS: &str = "Not all of its digits are the plain ones from 0 to 9. Others, such as \
                      full-width digits, can look the same. Type plain ones instead.";
const LETTERS: &str = "One of its letters only looks like a plain one from a to z. Type plain \
                       ones instead.";
const DOT: &str = "It has a dot at the end: leave the dot out.";

/// More to say of `value`, which its type refused with nothing but the
/// rule, by what `check`, that rule, makes of the value as it reads. An
/// odd character is the reason only where the value would fit without it.
/// Otherwise it is what is wrong with the one its user sees. Empty when
/// the value is just what it looks like.
pub(super) fn reason(value: &str, check: impl Fn(&str) -> Result<(), String>) -> String {
    let shown: String = value.chars().filter(|c| !hidden(*c)).collect();
    // By itself first: a type of one's own can ask for the very letters
    // that look like plain ones.
    if shown != value && check(&shown).is_ok() {
        return value.chars().find_map(unseen).unwrap_or_default();
    }
    let read: String = shown.chars().map(|c| taken_for(c).unwrap_or(c)).collect();
    let why = match check(&read) {
        Ok(()) => return value.chars().find_map(odd).unwrap_or_default(),
        Err(why) => why,
    };
    let dot = read
        .strip_suffix('.')
        .is_some_and(|rest| check(rest).is_ok());
    match why.is_empty() && dot {
        true => DOT.into(),
        false => why,
    }
}

fn hidden(c: char) -> bool {
    shows_nothing(c) || (c.is_control() && c != '\t')
}

fn unseen(c: char) -> Option<String> {
    let code = u32::from(c);
    hidden(c).then(|| {
        format!(
            "It has a character that doesn't show, U+{code:04X}. Remove it, or type the value \
             again."
        )
    })
}

/// What is odd about `c`, if anything is. A letter or a digit isn't named,
/// as it can be a part of a secret.
fn odd(c: char) -> Option<String> {
    if hidden(c) {
        return unseen(c);
    }
    let plain = match taken_for(c)? {
        '0'..='9' => return Some(DIGITS.into()),
        'a'..='z' | 'A'..='Z' => return Some(LETTERS.into()),
        // Too small to tell in a sentence.
        '.' => "dot".into(),
        ',' => "comma".into(),
        c => sign(c),
    };
    Some(format!(
        "It has {}, which only looks like a plain {plain}. Type a plain one instead.",
        named(c)
    ))
}

#[cfg(test)]
#[path = "odd_tests.rs"]
mod tests;
