//! Whether a recording is of what its step says now. The app asks as it is
//! built, so that no text ships without the voice and the caption that go
//! with it: the caption has the sentences, word by word, and a stamp that
//! only the recorder writes, of the text and the sound together.

use super::Said;

/// What a step says, byte by byte: its sentences, a space between two.
struct Text<'a> {
    said: &'a [Said],
    at: usize,
}

impl<'a> Text<'a> {
    const fn of(said: &'a [Said]) -> Self {
        Self { said, at: 0 }
    }

    const fn next(&mut self) -> Option<u8> {
        let Some((first, rest)) = self.said.split_first() else {
            return None;
        };
        let text = first.text.as_bytes();
        if self.at < text.len() {
            self.at += 1;
            return Some(text[self.at - 1]);
        }
        (self.said, self.at) = (rest, 0);
        match rest.is_empty() {
            true => None,
            false => Some(b' '),
        }
    }

    /// Whether the string that opens at `at` in `json` is what comes next,
    /// and where it closes.
    const fn goes_on(&mut self, json: &[u8], mut at: usize) -> Option<usize> {
        if json[at] != b'"' {
            return None;
        }
        at += 1;
        while json[at] != b'"' {
            if json[at] == b'\\' {
                at += 1;
                // No other escape is of a letter that a tour says.
                if !matches!(json[at], b'"' | b'\\') {
                    return None;
                }
            }
            match self.next() {
                Some(b) if b == json[at] => at += 1,
                _ => return None,
            }
        }
        Some(at)
    }

    const fn is_over(&mut self) -> bool {
        self.next().is_none()
    }
}

const fn blank(b: u8) -> bool {
    matches!(b, b' ' | b'\n' | b'\r' | b'\t')
}

/// Whether the key `key` stands at `at` in `json`, and where its value is.
const fn value_of(key: &str, json: &[u8], at: usize) -> Option<usize> {
    let key = key.as_bytes();
    let mut n = 0;
    while n < key.len() {
        if at + 1 + n >= json.len() || json[at + 1 + n] != key[n] {
            return None;
        }
        n += 1;
    }
    let mut at = at + 1 + n;
    if json[at] != b'"' {
        return None;
    }
    at += 1;
    while blank(json[at]) || json[at] == b':' {
        at += 1;
    }
    Some(at)
}

/// Where the string that opens at `at` closes.
const fn closes(json: &[u8], mut at: usize) -> usize {
    at += 1;
    while json[at] != b'"' {
        at += match json[at] {
            b'\\' => 2,
            _ => 1,
        };
    }
    at
}

const fn number(json: &[u8], mut at: usize) -> u64 {
    let mut n = 0;
    while json[at].is_ascii_digit() {
        n = n * 10 + (json[at] - b'0') as u64;
        at += 1;
    }
    n
}

/// Whether `json`, the caption beside the recording `opus`, is of `said`, as
/// `cargo tts install` saved the two.
pub const fn is_of(said: &[Said], opus: &[u8], json: &[u8]) -> bool {
    let (mut script, mut stamped, mut words) = (false, false, 0);
    let mut text = Text::of(said);
    let mut at = 0;
    while at < json.len() {
        if json[at] != b'"' {
            at += 1;
            continue;
        }
        if let Some(value) = value_of("script", json, at) {
            let mut whole = Text::of(said);
            let Some(end) = whole.goes_on(json, value) else {
                return false;
            };
            script = whole.is_over();
            at = end;
        } else if let Some(value) = value_of("w", json, at) {
            if words > 0 && !matches!(text.next(), Some(b' ')) {
                return false;
            }
            let Some(end) = text.goes_on(json, value) else {
                return false;
            };
            words += 1;
            at = end;
        } else if let Some(value) = value_of("stamp", json, at) {
            stamped = number(json, value) == stamp(said, opus) as u64;
            at = value;
        } else {
            at = closes(json, at);
        }
        at += 1;
    }
    script && stamped && words > 0 && text.is_over()
}

/// What tells a recording of these sentences from any other: of the text and
/// of the checksums that the pages of the sound's file have.
pub const fn stamp(said: &[Said], opus: &[u8]) -> u32 {
    let mut stamp = 0x811c_9dc5;
    let mut text = Text::of(said);
    while let Some(b) = text.next() {
        stamp = mixed(stamp, b);
    }
    let mut page = 0;
    while page < opus.len() {
        let mut n = 22;
        while n < 26 {
            stamp = mixed(stamp, opus[page + n]);
            n += 1;
        }
        // Its body follows its header and the lengths of the body's parts.
        let parts = opus[page + 26] as usize;
        let mut long = 27 + parts;
        n = 0;
        while n < parts {
            long += opus[page + 27 + n] as usize;
            n += 1;
        }
        page += long;
    }
    stamp
}

/// FNV-1a, a byte at a time.
const fn mixed(stamp: u32, b: u8) -> u32 {
    (stamp ^ b as u32).wrapping_mul(0x0100_0193)
}
