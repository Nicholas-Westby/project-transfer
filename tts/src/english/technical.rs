//! Numbers, key combinations and file names stay one caption word apiece.

use super::English;

impl English {
    pub(super) fn technical(&self, word: &str) -> Option<String> {
        let mut out = Vec::new();
        let compact = if word.contains(',') {
            group_digits(word)?
        } else {
            word.to_owned()
        };
        let word = compact.as_str();
        let number = word.trim_start_matches('-').trim_end_matches(['%', '×']);
        let decimal = number.split_once('.').is_some_and(|(a, b)| {
            !b.is_empty() && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit())
        });
        let mut rest = word;
        while !rest.is_empty() {
            if rest.starts_with(|c: char| c.is_ascii_digit()) {
                let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
                let digits = &rest[..rest.len() - after.len()];
                let mut expanded = Vec::new();
                // Keep all digits of a fraction and any explicit leading zero.
                let fraction = decimal && rest != word.trim_start_matches('-');
                if digits.starts_with('0') || digits.len() > 9 || fraction {
                    for d in digits.bytes() {
                        expanded.push(SMALL[(d - b'0') as usize]);
                    }
                } else {
                    cardinal(digits.parse().ok()?, &mut expanded);
                }
                for part in expanded {
                    out.push(self.sounds(part, "", None)?);
                }
                rest = after;
                continue;
            }
            let c = rest.chars().next()?;
            if c.is_alphabetic() {
                let after = rest.trim_start_matches(char::is_alphabetic);
                let part = &rest[..rest.len() - after.len()];
                if part.len() == 1 {
                    out.push(self.spell(&part.to_ascii_uppercase())?);
                } else if let Some(s) = self.sounds(part, "", None) {
                    out.push(s);
                } else {
                    // Try separate words only after looking up the whole
                    // name, so "macOS" keeps its special reading.
                    let (first, _) = part.as_bytes().windows(2).enumerate().find(|(_, pair)| {
                        pair[0].is_ascii_lowercase() && pair[1].is_ascii_uppercase()
                    })?;
                    out.push(self.sounds(&part[..first + 1], "", None)?);
                    rest = &rest[first + 1..];
                    continue;
                }
                rest = after;
                continue;
            }
            let spoken = match c {
                '.' if decimal => "point",
                '.' => "dot",
                '/' => "slash",
                '\\' => "backslash",
                '%' => "percent",
                '+' => "plus",
                '&' => "and",
                '@' => "at",
                '#' => "number",
                '×' => "times",
                '-' if rest == word => "minus",
                '-' | '_' => {
                    rest = &rest[1..];
                    continue;
                }
                _ => return None,
            };
            out.push(self.sounds(spoken, "", None)?);
            rest = &rest[c.len_utf8()..];
        }
        (!out.is_empty()).then(|| out.join(" "))
    }
}

/// A comma inside a word can only be a thousands separator.
fn group_digits(word: &str) -> Option<String> {
    let number = word.trim_start_matches('-').trim_end_matches(['%', '×']);
    let (integral, fraction) = number.split_once('.').unwrap_or((number, ""));
    if fraction.contains(',') {
        return None;
    }
    let mut groups = integral.split(',');
    let whole = groups.next()?;
    if !(1..=3).contains(&whole.len())
        || !whole.bytes().all(|c| c.is_ascii_digit())
        || !groups.all(|digits| digits.len() == 3 && digits.bytes().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    Some(word.replace(',', ""))
}

const SMALL: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

fn cardinal(n: usize, words: &mut Vec<&'static str>) {
    for (scale, name) in [
        (1_000_000, "million"),
        (1_000, "thousand"),
        (100, "hundred"),
    ] {
        if n >= scale {
            cardinal(n / scale, words);
            words.push(name);
            if !n.is_multiple_of(scale) {
                cardinal(n % scale, words);
            }
            return;
        }
    }
    if n < 20 {
        words.push(SMALL[n]);
    } else {
        words.push(TENS[n / 10]);
        if !n.is_multiple_of(10) {
            words.push(SMALL[n % 10]);
        }
    }
}
