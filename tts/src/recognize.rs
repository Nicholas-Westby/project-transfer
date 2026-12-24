//! Moonshine base reads the finished PCM back. The encoder runs once
//! per passage, and the decoder reuses attention keys and values until EOS.
use crate::{audio, english::English, runtime};
use anyhow::{Context, Result, ensure};
use ort::{
    environment::Environment,
    session::Session,
    value::{DynValue, Tensor},
};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

const RATE: usize = 16_000;
const START: i64 = 1;
const END: i64 = 2;

#[derive(Deserialize)]
struct Tokenizer {
    model: Vocabulary,
}
#[derive(Deserialize)]
struct Vocabulary {
    vocab: HashMap<String, usize>,
}

pub struct Listener {
    encoder: Session,
    decoder: Session,
    tokens: Vec<String>,
}

impl Listener {
    pub fn load(env: &Environment, dir: &Path) -> Result<Self> {
        let config = std::fs::read(dir.join("moonshine-base-tokenizer.json"))?;
        let tokenizer: Tokenizer = serde_json::from_slice(&config)?;
        let mut tokens = vec![String::new(); tokenizer.model.vocab.len()];
        for (s, i) in tokenizer.model.vocab {
            *tokens.get_mut(i).context("Invalid token index")? = s;
        }
        Ok(Self {
            encoder: runtime::open(env, &dir.join("moonshine-base-encoder.onnx"))?,
            decoder: runtime::open(env, &dir.join("moonshine-base-decoder.onnx"))?,
            tokens,
        })
    }

    pub fn listen(&mut self, pcm: &[f32]) -> Result<String> {
        let mut speech = audio::for_recognition(pcm);
        let mut result = Vec::new();
        while speech.len() > 20 * RATE {
            let at = cut(&speech);
            let rest = speech.split_off(at);
            result.push(self.passage(speech)?);
            speech = rest;
        }
        result.push(self.passage(speech)?);
        Ok(result.join(" "))
    }

    fn passage(&mut self, x: Vec<f32>) -> Result<String> {
        // Bound the decode even if the model gets stuck repeating itself.
        let limit = (x.len() * 7).div_ceil(RATE) + 4;
        let mut hidden = self.encoder.run(ort::inputs! {
            "input_values" => Tensor::from_array(([1, x.len()], x))?
        })?;
        let states = hidden
            .remove("last_hidden_state")
            .context("Missing encoder output")?;
        let mut past = HashMap::<String, DynValue>::new();
        for input in self.decoder.inputs() {
            if input.name().starts_with("past_key_values.") {
                let empty = Tensor::from_array(([1, 8, 0, 52], Vec::<f32>::new()))?;
                past.insert(input.name().to_owned(), empty.into_dyn());
            }
        }
        let mut last = START;
        let mut text = Vec::new();
        for step in 0..limit {
            let mut feeds = ort::inputs! {
                "input_ids" => Tensor::from_array(([1, 1], vec![last]))?,
                "encoder_hidden_states" => &states,
                "use_cache_branch" => Tensor::from_array(([1], vec![step > 0]))?,
            };
            for (name, tensor) in &past {
                feeds.push((name.as_str().into(), tensor.into()));
            }
            let out = self.decoder.run(feeds)?;
            let (_, logits) = out
                .get("logits")
                .context("Missing decoder output")?
                .try_extract_tensor::<f32>()?;
            let (id, _) = logits
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .context("Empty token scores")?;
            last = id as i64;
            if last == END {
                break;
            }
            if last > END {
                append(&mut text, self.tokens.get(id).context("Unknown token")?);
            }
            for (key, value) in out {
                if let Some(suffix) = key.strip_prefix("present.")
                    && (step == 0 || key.contains(".decoder."))
                {
                    past.insert(format!("past_key_values.{suffix}"), value);
                }
            }
        }
        ensure!(
            last == END,
            "Recognition didn't reach the end of the recording"
        );
        Ok(String::from_utf8(text)?.trim().to_owned())
    }
}

// Long takes split in the longest quiet interval between 8 and 20 s.
fn cut(x: &[f32]) -> usize {
    let hop = RATE / 100;
    let frames = x[..20 * RATE]
        .chunks_exact(hop)
        .map(|f| f.iter().map(|s| s * s).sum::<f32>())
        .collect::<Vec<_>>();
    let floor = frames.iter().copied().fold(0., f32::max) * 0.0001;
    let (mut best, mut length, mut run) = (800, 0, 0);
    for (i, &v) in frames.iter().enumerate().skip(800) {
        run = if v <= floor { run + 1 } else { 0 };
        if run > length || (length == 0 && v < frames[best]) {
            best = i - run / 2;
            length = run;
        }
    }
    best * hop
}

fn append(bytes: &mut Vec<u8>, piece: &str) {
    if let Some(hex) = piece.strip_prefix("<0x").and_then(|s| s.strip_suffix('>'))
        && let Ok(byte) = u8::from_str_radix(hex, 16)
    {
        bytes.push(byte);
    } else {
        bytes.extend(piece.replace('▁', " ").as_bytes());
    }
}

// Ignore sentence punctuation and word breaks such as "un tick", while
// keeping symbols that change a reading, especially in technical instructions.
fn plain(text: &str) -> String {
    text.split_whitespace()
        .map(|word| crate::english::split(word).1)
        .collect::<String>()
        .replace(['’', '\''], "")
        .to_lowercase()
}

pub fn matches(english: &English, script: &str, heard: &str) -> bool {
    if plain(script) == plain(heard) {
        return true;
    }
    // Spelling can differ even when all the sounds match.
    let sounds = |s: &str| -> Option<String> {
        let words = english.read(s).ok()?;
        Some(
            words
                .iter()
                .flatten()
                .flat_map(|word| word.phonemes.chars())
                .filter(|c| c.is_alphabetic())
                .collect(),
        )
    };
    sounds(script).is_some_and(|said| Some(said) == sounds(heard))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spoken_symbols_and_decimal_points_are_significant() {
        assert_eq!(
            plain("Untick the project’s box."),
            plain("Un tick the project's box!")
        );
        for (script, heard) in [("25%", "25"), ("1.2", "12"), ("C++", "C"), ("-5", "5")] {
            assert_ne!(plain(script), plain(heard));
        }
    }

    #[test]
    fn a_pause_is_split_in_the_middle() {
        let mut x = vec![0.5; 22 * RATE];
        x[10 * RATE..14 * RATE].fill(0.);
        assert!(cut(&x).abs_diff(12 * RATE) <= RATE / 100);
    }

    #[test]
    fn token_pieces_include_spaces_and_individual_utf8_bytes() {
        let mut bytes = vec![];
        for piece in ["▁caf", "<0xC3>", "<0xA9>"] {
            append(&mut bytes, piece);
        }
        assert_eq!(bytes, " café".as_bytes());
    }
}
