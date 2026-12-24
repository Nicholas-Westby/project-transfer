// SPDX-License-Identifier: Apache-2.0
//! US English for the Kokoro model. Adapted from hexgrad's misaki 0.9.4
//! (en.py). Each caption word keeps its punctuation even when spoken as
//! several words. Unknown words need an explicit reading.

mod forms;
mod technical;
#[cfg(test)]
mod tests;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Word {
    pub text: String,
    pub phonemes: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Reading {
    Single(String),
    Alternatives(HashMap<String, Option<String>>),
}

pub struct English {
    dictionary: HashMap<String, Reading>,
    terms: HashMap<String, String>,
}

impl English {
    pub fn load(dir: &Path) -> Result<Self> {
        let mut dictionary = HashMap::new();
        // The hand-checked entries take precedence when both lists know a word.
        for file in ["us_silver.json", "us_gold.json"] {
            let path = dir.join(file);
            let bytes = fs::read(&path).with_context(|| format!("Opening {}", path.display()))?;
            let entries: HashMap<String, Reading> = serde_json::from_slice(&bytes)
                .with_context(|| format!("Reading {}", path.display()))?;
            dictionary.extend(entries);
        }
        Ok(Self {
            dictionary,
            terms: serde_json::from_str(include_str!("../data/terms.json"))?,
        })
    }

    /// A lowercase key applies to all cases. Use a capital for a name
    /// whose reading should leave the ordinary word alone.
    pub fn pronounce(&mut self, word: &str, sounds: &str) -> Result<()> {
        ensure!(
            !word.is_empty() && !word.contains(char::is_whitespace),
            "A pronunciation needs one written word"
        );
        let vocab: HashMap<char, u16> = serde_json::from_str(include_str!("../data/vocab.json"))?;
        ensure!(
            sounds.chars().all(|c| vocab.contains_key(&c))
                && sounds.split(' ').all(|part| part
                    .chars()
                    .any(|c| c.is_alphabetic() && !matches!(c, 'ˈ' | 'ˌ'))),
            "Use Kokoro phonemes for {word}, with one space between spoken words"
        );
        self.terms.insert(word.replace('’', "'"), sounds.to_owned());
        Ok(())
    }

    pub fn read(&self, script: &str) -> Result<Vec<Vec<Word>>> {
        let words: Vec<_> = script.split_whitespace().collect();
        ensure!(!words.is_empty(), "There are no words to read");
        words
            .split_inclusive(|word| ends_sentence(word))
            .map(|part| self.sentence(part))
            .collect()
    }

    fn sentence(&self, words: &[&str]) -> Result<Vec<Word>> {
        // Read right to left so "the" and "to" know the next *sound*,
        // including in "the hour", "the user" and "the API".
        let mut following = None;
        let mut spoken = Vec::with_capacity(words.len());
        for (i, &text) in words.iter().enumerate().rev() {
            let (lead, body, end) = split(text);
            ensure!(
                !body.is_empty(),
                "Attach punctuation {text:?} to the word it belongs to"
            );
            if end.contains(['.', ',', '!', '?', ';', ':', '…', '—']) {
                following = None;
            }
            let previous = i
                .checked_sub(1)
                .map(|n| split(words[n]).1)
                .unwrap_or_default();
            let normalized = body.replace('’', "'");
            let sounds = self
                .sounds(&normalized, previous, following)
                .or_else(|| self.technical(&normalized))
                .with_context(|| {
                    format!("Unknown word {body:?}. Give it a pronunciation or reword the line.")
                })?;
            following = sounds
                .chars()
                .find(|c| !matches!(*c, 'ˌ' | 'ˈ'))
                .map(forms::vowel);
            let lead = lead.replace(['‘', '\''], "“");
            let end = end.replace(['’', '\''], "”");
            let phonemes = format!("{lead}{sounds}{end}")
                .replace('ɾ', "T")
                .replace('ʔ', "t")
                .replace(['[', '{'], "(")
                .replace([']', '}'], ")");
            spoken.push(Word {
                text: text.to_owned(),
                phonemes,
            });
        }
        spoken.reverse();
        Ok(spoken)
    }

    fn sounds(&self, word: &str, previous: &str, following: Option<bool>) -> Option<String> {
        let low = word.to_lowercase();
        if let Some(fixed) = self.terms.get(word).or_else(|| self.terms.get(&low)) {
            return Some(fixed.clone());
        }
        let weak = match low.as_str() {
            "a" => Some("ɐ"),
            "an" => Some("ɐn"),
            "am" if word == "am" && following.is_some() => Some("ɐm"),
            "i" => Some("ˌI"),
            "the" => Some(if following == Some(true) {
                "ði"
            } else {
                "ðə"
            }),
            "to" => Some(match following {
                Some(true) => "tʊ",
                Some(false) => "tə",
                None => "tu",
            }),
            "in" => Some(if following.is_some() { "ɪn" } else { "ˈɪn" }),
            _ => None,
        };
        if let Some(s) = weak {
            return Some(s.to_owned());
        }
        let known = |base: &str| self.lookup(base, previous, following.is_none());
        let mut sounds = known(word).or_else(|| forms::inflected(word, known))?;
        if word.starts_with(char::is_uppercase) {
            forms::stress(&mut sounds);
        }
        Some(sounds)
    }

    fn lookup(&self, word: &str, previous: &str, last: bool) -> Option<String> {
        let low = word.to_lowercase();
        if let Some(fixed) = self.terms.get(word).or_else(|| self.terms.get(&low)) {
            return Some(fixed.clone());
        }
        if capitals(word) && !self.dictionary.contains_key(word) {
            return self.spell(word);
        }
        let entry = self
            .dictionary
            .get(word)
            .or_else(|| self.dictionary.get(&low))
            .or_else(|| {
                let mut title = low.clone();
                title.get_mut(..1)?.make_ascii_uppercase();
                self.dictionary.get(&title)
            })?;
        match entry {
            Reading::Single(s) => Some(s.clone()),
            Reading::Alternatives(forms) => {
                let key = match previous.to_ascii_lowercase().as_str() {
                    _ if last && forms.contains_key("None") => "None",
                    "has" | "have" | "had" | "already" => "VBN",
                    "the" | "a" | "an" | "your" | "this" | "each" => "NOUN",
                    "to" | "can" | "will" | "should" | "must" => "VERB",
                    "" if low == "close" || low == "record" => "VERB",
                    _ => "DEFAULT",
                };
                forms.get(key).or_else(|| forms.get("DEFAULT"))?.clone()
            }
        }
    }

    fn spell(&self, word: &str) -> Option<String> {
        let mut out = String::new();
        for c in word.chars() {
            let Reading::Single(s) = self.dictionary.get(&c.to_string())? else {
                return None;
            };
            out.push_str(&s.replace('ˈ', "ˌ"));
        }
        let at = out.rfind('ˌ')?;
        out.replace_range(at..at + 'ˌ'.len_utf8(), "ˈ");
        Some(out)
    }
}

fn capitals(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|c| c.is_ascii_uppercase())
}

pub(crate) fn split(text: &str) -> (&str, &str, &str) {
    let after = text.trim_start_matches(['"', '“', '‘', '\'', '(', '[', '{']);
    let body = after.trim_end_matches([
        '.', '!', '?', '…', ',', ';', ':', '"', '”', '’', '\'', ')', ']', '}',
    ]);
    (
        &text[..text.len() - after.len()],
        body,
        &after[body.len()..],
    )
}

fn ends_sentence(text: &str) -> bool {
    let (_, body, end) = split(text);
    end.contains(['!', '?', '…'])
        || (end.contains('.') && !matches!(body, "Mr" | "Ms" | "Mrs" | "Dr" | "e.g" | "i.e"))
}
