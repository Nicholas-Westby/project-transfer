//! The guide's voice, one sentence of model input and the word boundaries
//! predicted along with its sound. Inference itself lives outside this module.

mod style;

use crate::{Word, audio::RATE, english};
use anyhow::{Context, Result, ensure};
use std::collections::HashMap;
use std::path::Path;

const LIMIT: usize = 508; // The remaining two positions are padding.
const PUNCTUATION: &str = ";:,.!?—–…\"«»“”()[]{}¡¿'‘’";

pub struct Voice {
    vocab: HashMap<char, i64>,
    styles: Vec<[f32; 256]>,
}

pub struct Input {
    pub ids: Vec<i64>,
    pub style: [f32; 256],
    spans: Vec<Span>,
}

struct Span {
    text: String,
    from: usize,
    to: usize,
}

impl Voice {
    pub fn load(path: &Path) -> Result<Self> {
        Ok(Self {
            vocab: serde_json::from_str(include_str!("../data/vocab.json"))?,
            styles: style::teacher(path).with_context(|| format!("Reading {}", path.display()))?,
        })
    }

    pub fn input(&self, words: &[english::Word]) -> Result<Input> {
        ensure!(!words.is_empty(), "A sentence needs at least one word");
        let mut ids = vec![0];
        let mut spans = Vec::with_capacity(words.len());
        for word in words {
            if !spans.is_empty() {
                ids.push(self.vocab[&' ']);
            }
            // Punctuation tells Kokoro how to say the sentence. The pause
            // it adds at a comma or full stop belongs to neither word.
            let mut from = None;
            let mut to = 0;
            for c in word.phonemes.chars() {
                let punctuation = PUNCTUATION.contains(c);
                let Some(&id) = self.vocab.get(&c) else {
                    ensure!(punctuation, "Unknown sound {c:?} in {:?}", word.text);
                    continue;
                };
                ids.push(id);
                if !punctuation && c != ' ' {
                    from.get_or_insert(ids.len() - 1);
                    to = ids.len();
                }
            }
            spans.push(Span {
                text: word.text.clone(),
                from: from.with_context(|| format!("No sounds for {:?}", word.text))?,
                to,
            });
        }
        let sounds = ids.len() - 1;
        ensure!(
            sounds <= LIMIT,
            "This sentence has {sounds} sounds. Split it into shorter sentences of at most {LIMIT} sounds each."
        );
        ids.push(0);
        // Row zero is for one sound. Neither padding token counts.
        Ok(Input {
            ids,
            style: self.styles[sounds - 1],
            spans,
        })
    }
}

impl Input {
    pub fn timings(&self, durations: &[i64], samples: usize) -> Result<Vec<Word>> {
        ensure!(
            durations.len() == self.ids.len(),
            "Kokoro returned the wrong number of durations"
        );
        let mut edges = Vec::with_capacity(durations.len() + 1);
        let mut total = 0.;
        for &frames in durations {
            ensure!(frames >= 0, "Kokoro returned a negative duration");
            edges.push(total);
            total += frames as f64;
        }
        ensure!(total > 0. && samples > 0, "Kokoro returned no speech");
        // The first edge includes the leading pad. The sound typically
        // starts 30 ms before its predicted boundary. After a pause the
        // audio pass further aligns the caption to the actual onset.
        let scale = samples as f64 / RATE as f64 / total;
        let time = |i: usize| (edges[i] * scale - 0.030).max(0.) as f32;
        self.spans
            .iter()
            .map(|span| {
                let s = time(span.from);
                let e = time(span.to);
                ensure!(s < e, "Kokoro returned no duration for {:?}", span.text);
                Ok(Word {
                    w: span.text.clone(),
                    s,
                    e,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
