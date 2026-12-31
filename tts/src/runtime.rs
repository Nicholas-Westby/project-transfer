//! CPU sessions for the offline renderer and the independent word check.
//! Load these in separate passes to avoid keeping all three networks in RAM.
use crate::{Word, audio, english, kokoro};
use anyhow::{Context, Result};
use ort::{environment::Environment, ep, logging::LogLevel, session::Session, value::TensorRef};
use std::path::Path;

/// How fast the voice reads, 1 being its own speed. Every sound gets longer
/// by the same share, and so does every step, so that the voice doesn't seem
/// to hurry over some of them.
const SPEED: f32 = 0.8;

pub fn environment() -> Result<Environment> {
    Ok(ort::init()
        .with_name("Project Transfer narration")
        .with_telemetry(false)
        .build()?)
}

pub fn open(env: &Environment, path: &Path) -> ort::Result<Session> {
    Session::builder(env)?
        .with_intra_threads(1)?
        .with_inter_threads(1)?
        .with_log_level(LogLevel::Error)?
        .with_execution_providers([ep::CPU::default().with_arena_allocator(false).build()])?
        .commit_from_file(path)
}

pub struct Narrator {
    session: Session,
    voice: kokoro::Voice,
}

impl Narrator {
    pub fn load(env: &Environment, dir: &Path, voice: kokoro::Voice) -> Result<Self> {
        Ok(Self {
            session: open(env, &dir.join("kokoro-v1.0.onnx"))?,
            voice,
        })
    }

    pub fn speak(&mut self, sentences: &[Vec<english::Word>]) -> Result<(Vec<f32>, Vec<Word>)> {
        let mut parts = Vec::new();
        let mut rest = sentences;
        while let Some(first) = rest.first() {
            let mut reading = first.clone();
            let mut lengths = vec![first.len()];
            let mut input = self.voice.input(first)?;
            // The sentences of a step share the model's context and
            // intonation, up to its token limit.
            for next in &rest[1..] {
                reading.extend_from_slice(next);
                let Ok(longer) = self.voice.input(&reading) else {
                    break;
                };
                input = longer;
                lengths.push(next.len());
            }
            let (group, later) = rest.split_at(lengths.len());
            let (samples, words) = self.infer(&input)?;
            if let Some(pieces) = audio::phrases::split(&samples, &words, &lengths) {
                parts.extend(pieces);
            } else {
                // There was no clean boundary. Say these sentences separately.
                for text in group {
                    let input = self.voice.input(text)?;
                    parts.push(self.infer(&input)?);
                }
            }
            rest = later;
        }
        audio::assemble(parts)
    }

    fn infer(&mut self, input: &kokoro::Input) -> Result<(Vec<f32>, Vec<Word>)> {
        let out = self.session.run(ort::inputs! {
                "input_ids" => TensorRef::from_array_view(([1, input.ids.len()], input.ids.as_slice()))?,
                "style" => TensorRef::from_array_view(([1, 256], input.style.as_slice()))?,
                "speed" => TensorRef::from_array_view(([1], [SPEED].as_slice()))?,
            })?;
        let (_, samples) = out
            .get("waveform")
            .context("Missing waveform")?
            .try_extract_tensor::<f32>()?;
        let (_, durations) = out
            .get("duration")
            .context("Missing durations")?
            .try_extract_tensor::<i64>()?;
        let words = input.timings(durations, samples.len())?;
        Ok((samples.to_vec(), words))
    }
}
