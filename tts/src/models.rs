//! Only the explicit setup command contacts model publishers. The same
//! pinned bytes are required for an online install and an offline copy.
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn directory() -> PathBuf {
    std::env::var_os("PT_TTS_MODELS").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("target/models"),
        PathBuf::from,
    )
}

struct Asset {
    name: &'static str,
    url: &'static str,
    bytes: u64,
    digest: &'static str,
}

const ASSETS: &[Asset] = &[
    Asset {
        name: "kokoro-v1.0.onnx",
        url: "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.1/kokoro-v1.0.onnx",
        bytes: 325505369,
        digest: "beb0d1848dee9a49da392cc3df26958d46cfa35d321edf434f52949153f0df3a",
    },
    Asset {
        name: "voices-v1.0.bin",
        url: "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.1/voices-v1.0.bin",
        bytes: 28214398,
        digest: "bca610b8308e8d99f32e6fe4197e7ec01679264efed0cac9140fe9c29f1fbf7d",
    },
    Asset {
        name: "us_gold.json",
        url: "https://raw.githubusercontent.com/hexgrad/misaki/e820629b96334db28227df37f280e4836d46fadb/misaki/data/us_gold.json",
        bytes: 3000469,
        digest: "dc414872a49a28ae6c141463d502fd945f3b2fde040484fdc47d00cc4612686f",
    },
    Asset {
        name: "us_silver.json",
        url: "https://raw.githubusercontent.com/hexgrad/misaki/e820629b96334db28227df37f280e4836d46fadb/misaki/data/us_silver.json",
        bytes: 3099517,
        digest: "de8f67be911bb6c659187b4a65fd966b6a30e56350e0f790d763210b053ac475",
    },
    Asset {
        name: "moonshine-base-encoder.onnx",
        url: "https://huggingface.co/onnx-community/moonshine-base-ONNX/resolve/b1e9b6aae3c3c7298f10c3798393fdf38e8fbbad/onnx/encoder_model_quantized.onnx",
        bytes: 20513063,
        digest: "1dd9ab0a7f987113d30affcba5a068d11c8f90fa0223caa3e491ade431ad9751",
    },
    Asset {
        name: "moonshine-base-decoder.onnx",
        url: "https://huggingface.co/onnx-community/moonshine-base-ONNX/resolve/b1e9b6aae3c3c7298f10c3798393fdf38e8fbbad/onnx/decoder_model_merged_quantized.onnx",
        bytes: 42498870,
        digest: "cc9f3cd6698a369c6008b41aa60aa3fb3322e7f03c9bdf19d8e6b7200afca4f3",
    },
    Asset {
        name: "moonshine-base-tokenizer.json",
        url: "https://huggingface.co/onnx-community/moonshine-base-ONNX/resolve/b1e9b6aae3c3c7298f10c3798393fdf38e8fbbad/tokenizer.json",
        bytes: 3761754,
        digest: "7b913404bdd039af4756783218af4440bc07fb7d6d8258d677e34f95b3ec416f",
    },
];

impl Asset {
    fn valid(&self, path: &Path) -> Result<bool> {
        if !path.try_exists()? || path.metadata()?.len() != self.bytes {
            return Ok(false);
        }
        let mut file = File::open(path)?;
        let mut hash = Sha256::new();
        let mut buffer = [0; 65536];
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hash.update(&buffer[..count]);
        }
        Ok(hash
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
            == self.digest)
    }

    fn download(&self, dir: &Path, agent: &ureq::Agent) -> Result<()> {
        println!("Getting {} ({} MB)", self.name, self.bytes / 1_000_000);
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        let response = agent.get(self.url).call()?;
        let mut body = response.into_body().into_reader().take(self.bytes + 1);
        std::io::copy(&mut body, &mut file)?;
        file.flush()?;
        ensure!(
            self.valid(file.path())?,
            "Downloaded size or SHA-256 differs from the pinned file"
        );
        file.persist(dir.join(self.name))?;
        Ok(())
    }
}

pub fn setup(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    let lock = File::create(dir.join(".setup.lock"))?;
    lock.try_lock().context("Another setup is running")?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(1800)))
        .build()
        .into();
    for asset in ASSETS {
        if !asset.valid(&dir.join(asset.name))? {
            asset.download(dir, &agent).with_context(|| {
                format!(
                    "Could not install {}. Run cargo tts setup again.",
                    asset.name
                )
            })?;
        }
    }
    println!("Verified {} files in {}", ASSETS.len(), dir.display());
    Ok(())
}

pub fn verify(dir: &Path) -> Result<()> {
    for asset in ASSETS {
        let path = dir.join(asset.name);
        ensure!(
            asset.valid(&path)?,
            "Missing or damaged {}. Run cargo tts setup.",
            path.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_same_length_change_is_detected() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("model");
        let asset = Asset {
            name: "model",
            url: "",
            bytes: 3,
            digest: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        assert!(!asset.valid(&path)?);
        fs::write(&path, b"abc")?;
        assert!(asset.valid(&path)?);
        fs::write(&path, b"abd")?;
        assert!(!asset.valid(&path)?);
        Ok(())
    }
}
