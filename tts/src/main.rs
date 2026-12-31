//! Project Transfer's offline recording tool. Nothing here is linked into the app.
mod audio;
// What the tours say comes from here alone, for the app and for its voice.
#[path = "../../src/ui/tour/claims/mod.rs"]
#[allow(dead_code, unused_imports, unused_macros)]
mod claims;
mod english;
mod files;
mod kokoro;
mod models;
mod opus;
mod recognize;
mod runtime;

use anyhow::{Context, Result, bail, ensure};
use claims::{Said, Step, Target};
use files::{Caption, Recording};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Word {
    w: String,
    s: f32,
    e: f32,
}

/// What `install` takes for every step.
const ALL: &str = "all";

const HELP: &str = "Project Transfer narration

  cargo tts setup                   Download or verify the CPU models
  cargo tts preflight [STEP ...]    Print each word and its pronunciation
  cargo tts check [STEP ...]        Check the bundled recordings, words and timings
  cargo tts render [STEP ...]       Record and check previews in tts/target/tours
  cargo tts install STEP ...        Recheck and publish previews to assets/tours
  cargo tts install all             The same for every step
  cargo tts say \"TEXT\" FILE.wav     Record and check a new WAV and JSON caption

Edit src/ui/tour/claims/steps.rs to change what a step says, and
tts/pronunciations.json to change how a word is said.
Omit STEP to select every tour step, except when installing.";

struct Take {
    path: PathBuf,
    /// What the app's step says. A line of `say` is of none and never gets
    /// into the app.
    said: &'static [Said],
    script: String,
    sentences: Vec<Vec<english::Word>>,
}

fn steps() -> Vec<&'static Step> {
    Target::ALL.iter().map(|t| t.step()).collect()
}

/// What a step says as one text, as its recording and its caption have it.
fn script(said: &[Said]) -> String {
    said.iter().map(|s| s.text).collect::<Vec<_>>().join(" ")
}

fn pronunciations() -> Result<BTreeMap<String, String>> {
    let raw = std::fs::read(root().join("pronunciations.json"))?;
    serde_json::from_slice(&raw).context("Reading tts/pronunciations.json")
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn published() -> PathBuf {
    root().parent().unwrap().join("assets/tours")
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_default();
    let mut names: Vec<_> = args.collect();
    let dir = models::directory();
    match cmd.as_str() {
        "" | "-h" | "--help" => {
            println!("{HELP}");
            return Ok(());
        }
        "setup" if names.is_empty() => return models::setup(&dir),
        "install" if names.is_empty() => {
            bail!("Name the steps to install, e.g. cargo tts install pull, or say all")
        }
        "say" if names.len() != 2 => bail!("Use cargo tts say \"TEXT\" FILE.wav"),
        "preflight" | "render" | "install" | "check" | "say" => (),
        _ => bail!("{HELP}"),
    }
    let mut inputs = Vec::new();
    if cmd == "say" {
        let path = PathBuf::from(&names[1]);
        ensure!(
            path.extension().is_some_and(|s| s == "wav"),
            "The output filename must end in .wav"
        );
        ensure!(
            !path.try_exists()? && !path.with_extension("json").try_exists()?,
            "Choose a new filename for the recording and its caption"
        );
        let script = names[0].split_whitespace().collect::<Vec<_>>().join(" ");
        inputs.push((path, &[][..], script));
    } else {
        let folder = if cmd == "check" {
            published()
        } else {
            root().join("target/tours")
        };
        let mut steps = steps();
        if names.is_empty() || (cmd == "install" && names == [ALL]) {
            names = steps.iter().map(|s| s.name.into()).collect();
        }
        for name in names {
            let at = steps.iter().position(|s| s.name == name).with_context(|| {
                format!("Unknown or repeated step {name:?}. Check src/ui/tour/claims/steps.rs.")
            })?;
            let said = steps.remove(at).said;
            let kind = if cmd == "check" { "opus" } else { "wav" };
            let path = folder.join(name).with_extension(kind);
            inputs.push((path, said, script(said)));
        }
    }

    models::verify(&dir)?;
    let mut english = english::English::load(&dir)?;
    for (word, sounds) in pronunciations()? {
        english.pronounce(&word, &sounds)?;
    }
    let voice = kokoro::Voice::load(&dir.join("voices-v1.0.bin"))?;
    let mut takes = Vec::new();
    // Resolve every word before committing time and memory to inference.
    for (path, said, script) in inputs {
        let sentences = english
            .read(&script)
            .with_context(|| format!("{} (edit tts/pronunciations.json)", path.display()))?;
        for part in &sentences {
            voice.input(part)?;
        }
        if cmd == "preflight" {
            println!("{}", path.file_stem().unwrap().to_string_lossy());
            for word in sentences.iter().flatten() {
                println!("  {}  /{}/", word.text, word.phonemes);
            }
        }
        takes.push(Take {
            path,
            said,
            script,
            sentences,
        });
    }
    if cmd == "preflight" {
        return Ok(());
    }

    let env = runtime::environment()?;
    if cmd == "say" || cmd == "render" {
        let mut narrator = runtime::Narrator::load(&env, &dir, voice)?;
        for take in &takes {
            println!("Recording {}", take.path.display());
            let (samples, words) = narrator.speak(&take.sentences)?;
            let recording = Recording {
                audio: audio::encode(&samples),
                caption: Caption {
                    script: take.script.clone(),
                    stamp: None,
                    words,
                },
            };
            recording.save(&take.path, cmd != "say")?;
        }
    }
    // Kokoro has been released. Measure the encoded file the app would play.
    let mut listener = recognize::Listener::load(&env, &dir)?;
    let mut failed = 0;
    for take in &takes {
        let mut check = || -> Result<Recording> {
            let mut recording = Recording::load(&take.path)?;
            let mut pcm = recording.validate(&take.script)?;
            if cmd == "install" {
                // Check what the app will play, not what it was made from.
                recording = recording.packed(take.said, &pcm)?;
                pcm = recording.validate(&take.script)?;
            }
            if cmd == "install" || cmd == "check" {
                recording.passes(take.said)?;
            }
            let report = audio::check(&pcm, &recording.caption.words)?;
            let heard = listener.listen(&pcm)?;
            ensure!(
                recognize::matches(&english, &take.script, &heard),
                "Check the pronunciation.\n  Expected {}\n  Heard    {}",
                take.script,
                heard
            );
            println!("{}  OK  {report}", take.path.display());
            Ok(recording)
        };
        // One that fails stays as it was and holds up none of the others.
        let done = check().and_then(|recording| {
            if cmd == "install" {
                let name = take.path.file_stem().unwrap();
                let path = published().join(name).with_extension("opus");
                recording.save(&path, true)?;
                println!("Installed {}", path.display());
            }
            Ok(())
        });
        if let Err(e) = done {
            eprintln!("{}  {e:#}", take.path.display());
            failed += 1;
        }
    }
    let others = if cmd == "install" && failed < takes.len() {
        " The others are installed."
    } else {
        ""
    };
    ensure!(
        failed == 0,
        "{failed} of {} recording(s) need review.{others}",
        takes.len()
    );
    Ok(())
}
