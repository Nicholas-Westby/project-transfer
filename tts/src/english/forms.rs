// SPDX-License-Identifier: Apache-2.0
//! English word endings and stress adapted from misaki for a US voice.

pub(super) fn vowel(c: char) -> bool {
    "AIOQWYaiuæɑɒɔəɛɜɪʊʌᵻɐ".contains(c)
}

/// A capitalized word that otherwise lacks stress ("It", "You") gets
/// secondary stress immediately before its first vowel.
pub(super) fn stress(sounds: &mut String) {
    if !sounds.contains(['ˈ', 'ˌ'])
        && let Some(at) = sounds.find(vowel)
    {
        sounds.insert(at, 'ˌ');
    }
}

pub(super) fn inflected(word: &str, lookup: impl Fn(&str) -> Option<String>) -> Option<String> {
    if let Some(base) = word.strip_suffix('s') {
        let mut stem = base
            .strip_suffix('\'')
            .and_then(&lookup)
            .or_else(|| {
                if base.ends_with('s') {
                    None
                } else {
                    lookup(base)
                }
            })
            .or_else(|| {
                base.strip_suffix("ie")
                    .and_then(|s| lookup(&format!("{s}y")))
            })
            .or_else(|| base.strip_suffix('e').and_then(&lookup))?;
        let ending = match stem.chars().last()? {
            'p' | 't' | 'k' | 'f' | 'θ' => "s",
            's' | 'z' | 'ʃ' | 'ʒ' | 'ʧ' | 'ʤ' => "ᵻz",
            _ => "z",
        };
        stem.push_str(ending);
        return Some(stem);
    }

    let ing = word.ends_with("ing");
    let base = word.strip_suffix(if ing { "ing" } else { "ed" })?;
    let mut stem = lookup(base)
        .or_else(|| lookup(&format!("{base}e")))
        .or_else(|| {
            let last = base.chars().last()?;
            let shorter = base.strip_suffix(last)?;
            if shorter.ends_with(last) || base.ends_with("ck") {
                lookup(shorter)
            } else {
                None
            }
        })
        .or_else(|| {
            base.strip_suffix('i')
                .and_then(|s| lookup(&format!("{s}y")))
        })?;

    // A 't' after an American English vowel can become a flap between vowels.
    let last = stem.chars().last()?;
    if last == 't'
        && stem
            .chars()
            .rev()
            .nth(1)
            .is_some_and(|c| "AIOWYiuæɑəɛɪɹʊʌ".contains(c))
    {
        stem.pop();
        stem.push('ɾ');
    }
    let ending = match last {
        _ if ing => "ɪŋ",
        'p' | 'k' | 'f' | 'θ' | 'ʃ' | 's' | 'ʧ' => "t",
        'd' | 't' => "ᵻd",
        _ => "d",
    };
    stem.push_str(ending);
    Some(stem)
}
