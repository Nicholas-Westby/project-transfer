//! Who this computer is, as its keys prove it, and the pairing code worked
//! out from two computers' keys.

use crate::store::write_atomic_private;
use anyhow::{Context, anyhow};
use sha2::{Digest, Sha256, Sha384};
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;

mod keys;
use keys::Keys;
pub use keys::signed;

/// In a file of its own beside an older version's `cert.der` and `key.der`:
/// put back, that version still finds its own, and leaves this one alone.
const FILE: &str = "mldsa65-p384.der";

#[derive(Clone)]
pub struct Identity {
    keys: Arc<Keys>,
    public: Arc<[u8]>,
}

impl Identity {
    /// Damaged keys are an error, not a reason to make new ones: every
    /// paired computer would take this one for a stranger.
    pub fn load_or_create(dir: &Path) -> anyhow::Result<Identity> {
        let path = dir.join(FILE);
        let keys = match std::fs::read(&path) {
            Ok(der) => Keys::from_der(&der).ok_or_else(|| {
                anyhow!(
                    "{} is damaged, and this computer proves who it is with it. Put it back \
                     from a backup. Without one, delete it, start Project Transfer again and \
                     pair every computer again.",
                    path.display()
                )
            })?,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                std::fs::create_dir_all(dir)
                    .with_context(|| format!("could not create {}", dir.display()))?;
                let keys = Keys::generate()?;
                write_atomic_private(&path, &keys.to_der())?;
                keys
            }
            Err(e) => {
                return Err(e).with_context(|| format!("could not read {}", path.display()));
            }
        };
        Ok(Identity::of(keys))
    }

    fn of(keys: Keys) -> Identity {
        Identity {
            public: keys.public().into(),
            keys: Arc::new(keys),
        }
    }

    /// What this computer shows others: both its public keys.
    pub fn public(&self) -> &[u8] {
        &self.public
    }

    /// `message` signed with both keys, or None when the system gives no
    /// random numbers.
    pub fn sign(&self, message: &[u8]) -> Option<Vec<u8>> {
        self.keys.sign(message)
    }

    pub fn fingerprint(&self) -> String {
        fingerprint_of(&self.public)
    }
}

/// What a paired computer is known by. It is of both public keys at once,
/// so neither can be swapped for another afterwards.
pub fn fingerprint_of(public: &[u8]) -> String {
    hex(&Sha384::digest(public))
}

/// Whether `fingerprint` was stored by a version of the app whose computers
/// had a certificate with one P-256 key. It was that certificate's SHA-256,
/// so the length tells.
pub fn is_older(fingerprint: &str) -> bool {
    fingerprint.len() == 64
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// None unless `text` is lowercase or uppercase hex of exactly `len` bytes.
pub fn unhex(text: &str, len: usize) -> Option<Vec<u8>> {
    if text.len() != len * 2 || !text.is_ascii() {
        return None;
    }
    (0..len)
        .map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

/// Bytes of fresh randomness each side adds to a pairing.
pub const NONCE_LEN: usize = 32;

pub fn nonce() -> [u8; NONCE_LEN] {
    rand::random()
}

/// What the initiator commits to before it sees the responder's nonce.
pub fn commitment(nonce: &[u8]) -> String {
    hex(&Sha256::digest(nonce))
}

/// Both sides show the same code, so the fingerprints are sorted; the nonces
/// keep their initiator-then-responder order. Because the initiator commits
/// to its nonce before seeing the other one, neither side can search for
/// keys or nonces that give a chosen code.
pub fn pairing_code(a: &str, b: &str, initiator_nonce: &[u8], responder_nonce: &[u8]) -> String {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    let input = format!(
        "{lo}\n{hi}\n{}\n{}",
        hex(initiator_nonce),
        hex(responder_nonce)
    );
    let digest = Sha256::digest(input.as_bytes());
    let n = u64::from_be_bytes(digest[..8].try_into().expect("sha256 is 32 bytes"));
    let six = format!("{:06}", n % 1_000_000);
    format!("{} {}", &six[..3], &six[3..])
}

#[cfg(test)]
#[path = "identity_tests.rs"]
pub(crate) mod tests;
