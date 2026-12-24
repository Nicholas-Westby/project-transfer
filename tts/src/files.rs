//! A recording and its caption travel together, as a WAV file to listen to
//! or as the Opus file the app embeds. Write both temporary files before
//! replacing either destination, including when reinstalling.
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

    /// The same take as the app embeds it.
    pub fn packed(self, samples: &[f32]) -> Result<Self> {
        let audio = opus::encode(samples)?;
        Ok(Self { audio, ..self })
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
    use crate::{catalog, published};

    #[test]
    fn the_app_embeds_the_current_scripts_with_their_word_times() -> Result<()> {
        let catalog = catalog()?;
        for (key, clip) in &catalog.clips {
            let path = published().join(key).with_extension("opus");
            let recording = Recording::load(&path)?;
            let pcm = recording
                .validate(&clip.script)
                .with_context(|| key.clone())?;
            audio::check(&pcm, &recording.caption.words).with_context(|| key.clone())?;
        }
        for file in fs::read_dir(published())? {
            let path = file?.path();
            if path
                .extension()
                .is_some_and(|ext| ext == "opus" || ext == "json")
            {
                assert!(
                    catalog
                        .clips
                        .contains_key(path.file_stem().unwrap().to_str().unwrap()),
                    "{}",
                    path.display()
                );
            }
        }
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
