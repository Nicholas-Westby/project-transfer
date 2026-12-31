# Recording the tours

Run these commands at the root of Project Transfer. The recorder is a
standalone Rust developer tool. It uses one CPU thread for inference and
releases the speech model before loading the recognizer. The desktop app
only reads the checked-in recordings (Ogg Opus) and captions (JSON).

```sh
cargo tts setup
cargo tts preflight pull
cargo tts render pull
```

The first build fetches the CPU version of ONNX Runtime through the pinned
`ort` crate. Setup downloads about 427 MB of models and US dictionaries into
`tts/target/models`. Downloads run one at a time and setup can skip files
that already match. Each file must match its pinned size and SHA-256 before
it replaces a cached file. Set `PT_TTS_MODELS` to use a different directory
or a verified copy of the seven files from another machine. After setup you
can run the tool offline. No scripts, text or recordings leave the computer.

## Edit a walkthrough

1. Edit the step's sentences in
   [steps.rs](../src/ui/tour/claims/steps.rs), each with the claims that back
   it. The recorder reads them from there and takes no text from anywhere
   else. [DEVELOPMENT.md](../DEVELOPMENT.md) says how to add a step, a claim
   and its test. Use a single space between words. The same text appears in
   the caption. A new step's recording has a lowercase filename stem.
2. Run `cargo tts preflight pull` to inspect the reading before recording.
   A word outside the dictionaries needs an entry in
   [pronunciations.json](pronunciations.json). For example,
   `"Sundial": "sˈʌndˌIəl"` gives the word a pronunciation using [Kokoro's
   sounds](data/vocab.json). Put a space between spoken words if a single
   written term expands to several. A lowercase key also covers capitalized
   uses. An exact match takes precedence.
3. Run `cargo tts render pull`. Listen to `tts/target/tours/pull.wav` and
   review its JSON. The voice blends three parts af_heart and one part
   af_bella. Every step has the same pace and the same 0.7 s between two
   sentences (`src/audio/timing.rs`), with as much from one step to the
   next, so that a tour sounds like one reading. The voice reads a step in
   one go, for its intonation to run on from sentence to sentence. An
   individual sentence can use at most 508 model tokens. Split long
   sentences at a natural pause.
4. Run `cargo tts install pull` to pack the preview as `assets/tours/pull.opus`,
   recheck it as the app will play it and copy its JSON along. The sentences
   must still be the same. It stamps the JSON with a checksum of the sentences
   and the sound, by which the app's build knows the pair: the app doesn't
   build while a step says anything else than its recording. Review and commit
   the sentences, recording and JSON together. A new render can vary slightly
   in timing, so always keep the pair from the same take.

No phrase may have a pause that nobody would make there, as in "Type into the
Search … commands field". The voice has a control for its pace, which slows it
down by such pauses, so its pace comes from `SPEED` in `src/runtime.rs`
instead, which makes every sound longer by the same share. The renderer cuts
what is left of a pause between two words without punctuation to 0.1 s
(`src/audio/phrases.rs`), and a recording with more than 0.15 s there fails
its check. Punctuation keeps its pause, so put a comma where one belongs.

Use `cargo tts check` to verify all shipped recordings. Preflight, render
and check accept space-separated step names and default to every step.
Install needs the names, or `all`. A step that fails its check stays as it
was and holds up none of the others.

After a change of the voice, record every step anew, so that a tour stays one
reading: `cargo tts render`, then `cargo tts install all`. For 40 steps the
first takes about 4 minutes of one core and 1.7 GB of memory.

For a new line outside the catalog,
`cargo tts say "Check the preview before you push." example.wav` creates
a new WAV and JSON without overwriting existing files.

## What gets checked

The renderer writes 24 kHz mono 16-bit PCM, and `install` packs it as Opus
at 96 kbit/s (`src/opus.rs`), about 80 KB a step. The caption uses one
`{ "w": "Pull", "s": 0.1, "e": 0.29 }` entry per written word, in seconds.
Kokoro predicts durations, then the renderer adjusts word edges using the
waveform. It targets −16 LUFS and limits peaks to −1 dBFS. The checker
reads back the saved files, checks levels, pauses, word timing and the stamp,
and compares Moonshine's transcription with the script. The recognizer can
mishear words. Listen to a flagged passage before changing a reading.

The tests use small synthetic signals and the shipped recordings. They
don't need the models or open an audio device.

```sh
cargo fmt --manifest-path tts/Cargo.toml --check
cargo clippy --manifest-path tts/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path tts/Cargo.toml
```

## Sources and notices

The recorder adapts Nicholas Westby's English narration code and technical
readings (`data/terms.json`) under the repository's [MIT license](../LICENSE).

- [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) by hexgrad
  supplies the voice model and the phoneme table in `data/vocab.json`.
  Nicholas Westby fitted the four delivery adjustments in `data/sliders.f16`
  to the English voices. The runtime files come from
  [kokoro-onnx](https://github.com/thewh1teagle/kokoro-onnx).
- The English pronunciation rules in `src/english.rs` and `src/english/`
  adapt the US English rules of [misaki](https://github.com/hexgrad/misaki)
  0.9.4 by hexgrad to Rust, with a smaller tokenizer, project terms and
  explicit readings for unknown words. Setup uses misaki's US dictionaries.
  The adapted rules, model, voice data, dictionaries and phoneme table use
  the [Apache License 2.0](Apache-2.0.txt).
- [Moonshine](https://github.com/moonshine-ai/moonshine) by Useful Sensors
  provides the speech recognizer through the
  [quantized base model](https://huggingface.co/onnx-community/moonshine-base-ONNX).
  It and Microsoft's [ONNX Runtime](https://github.com/microsoft/onnxruntime)
  are MIT licensed. Model files and the runtime are downloaded separately.
- [opus-pure](https://crates.io/crates/opus-pure) packs the recordings here
  and unpacks them in the app. It is a port of libopus to Rust, under the
  BSD 3-Clause license.
