//! A recording and its caption travel together, as a WAV file to listen to
//! or as the Opus file the app embeds. Write both temporary files before
//! replacing either destination, including when reinstalling.
use crate::claims::{Said, recorded};
use crate::{Word, audio, opus};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::Path;
use tempfile::NamedTempFile;

#[derive(Serialize, Deserialize)]
pub struct Caption {
    pub script: String,
    /// By this the app's build knows that the text and the sound were saved
    /// together. A preview has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stamp: Option<u32>,
    pub words: Vec<Word>,
}

pub struct Recording {
    /// The whole file, WAV or Opus.
    pub audio: Vec<u8>,
    pub caption: Caption,
}

impl Recording {
    pub fn load(path: &Path) -> Result<Self> {
        let audio = fs::read(path).context("Reading audio")?;
        let json = fs::read(path.with_extension("json")).context("Reading word times")?;
        let caption = serde_json::from_slice(&json)?;
        Ok(Self { audio, caption })
    }

    /// The same take as the app embeds it for the step that says `said`.
    pub fn packed(mut self, said: &[Said], samples: &[f32]) -> Result<Self> {
        self.audio = opus::encode(samples)?;
        self.caption.stamp = Some(recorded::stamp(said, &self.audio));
        Ok(self)
    }

    /// Whether the app builds with it, by the very check that its build makes.
    pub fn passes(&self, said: &[Said]) -> Result<()> {
        let caption = serde_json::to_vec(&self.caption)?;
        ensure!(
            recorded::is_of(said, &self.audio, &caption),
            "The caption and the sound weren't saved together. Install the step again."
        );
        Ok(())
    }

    pub fn validate(&self, script: &str) -> Result<Vec<f32>> {
        ensure!(
            self.caption.script == script,
            "The script changed. Render the step again."
        );
        let full = self
            .caption
            .words
            .iter()
            .map(|w| w.w.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        ensure!(
            full == script,
            "Each word must match the script with a single space between words"
        );
        if self.audio.starts_with(b"OggS") {
            opus::decode(&self.audio)
        } else {
            audio::decode(&self.audio)
        }
    }

    pub fn save(&self, path: &Path, replace: bool) -> Result<()> {
        let dir = path
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(dir)?;
        let json = path.with_extension("json");
        let mut caption = serde_json::to_vec_pretty(&self.caption)?;
        caption.push(b'\n');
        let mut text = NamedTempFile::new_in(dir)?;
        text.write_all(&caption)?;
        let mut speech = NamedTempFile::new_in(dir)?;
        speech.write_all(&self.audio)?;
        let old = if replace && path.try_exists()? {
            Some(fs::read(path)?)
        } else {
            None
        };
        let publish = |file: NamedTempFile, dest: &Path| -> Result<()> {
            if replace {
                file.persist(dest)?;
            } else {
                file.persist_noclobber(dest)?;
            }
            Ok(())
        };
        publish(speech, path)?;
        if let Err(e) = publish(text, &json) {
            if let Some(old) = old {
                fs::write(path, old)?;
            } else {
                fs::remove_file(path)?;
            }
            return Err(e);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ALL, published, script, steps};

    #[test]
    fn the_app_embeds_what_its_steps_say_now_with_the_word_times() -> Result<()> {
        let steps = steps();
        for step in &steps {
            let check = || -> Result<()> {
                let path = published().join(step.name).with_extension("opus");
                let recording = Recording::load(&path)?;
                let pcm = recording.validate(&script(step.said))?;
                recording.passes(step.said)?;
                audio::check(&pcm, &recording.caption.words)?;
                Ok(())
            };
            check().context(step.name)?;
            // `install all` is not of a step called that.
            assert_ne!(step.name, ALL);
        }
        for file in fs::read_dir(published())? {
            let path = file?.path();
            if path
                .extension()
                .is_some_and(|ext| ext == "opus" || ext == "json")
            {
                let name = path.file_stem().unwrap().to_str().unwrap();
                assert!(steps.iter().any(|s| s.name == name), "{}", path.display());
            }
        }
        Ok(())
    }

    #[test]
    fn a_sound_or_a_text_from_elsewhere_does_not_pass() -> Result<()> {
        let steps = steps();
        let [one, other, ..] = steps[..] else {
            unreachable!()
        };
        let load = |step: &crate::Step| {
            Recording::load(&published().join(step.name).with_extension("opus"))
        };
        load(one)?.passes(one.said)?;
        assert!(load(one)?.passes(other.said).is_err());
        let mixed = Recording {
            audio: load(other)?.audio,
            caption: load(one)?.caption,
        };
        assert!(mixed.passes(one.said).is_err());
        let mut edited = load(one)?;
        edited.caption.stamp = None;
        assert!(edited.passes(one.said).is_err());
        Ok(())
    }

    #[test]
    fn updating_a_take_preserves_the_audio_if_the_caption_cannot_be_saved() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("sample.opus");
        let rec = Recording::load(&published().join("pull.opus"))?;
        fs::write(&path, b"original")?;
        let json = path.with_extension("json");
        fs::create_dir(&json)?;
        assert!(rec.save(&path, true).is_err());
        assert_eq!(fs::read(&path)?, b"original");
        fs::remove_dir(json)?;
        rec.save(&path, true)?;
        let saved = Recording::load(&path)?;
        assert!(saved.validate("A different script.").is_err());
        saved.validate(&rec.caption.script)?;
        assert_eq!(saved.audio, rec.audio);
        assert_eq!(saved.caption.words, rec.caption.words);
        Ok(())
    }

    #[test]
    fn a_caption_collision_does_not_leave_a_half_written_take() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("sample.wav");
        let rec = Recording {
            audio: vec![1],
            caption: Caption {
                script: String::new(),
                stamp: None,
                words: vec![],
            },
        };
        fs::write(path.with_extension("json"), "keep")?;
        assert!(rec.save(&path, false).is_err());
        assert!(!path.exists());
        assert_eq!(fs::read_to_string(path.with_extension("json"))?, "keep");
        Ok(())
    }
}
