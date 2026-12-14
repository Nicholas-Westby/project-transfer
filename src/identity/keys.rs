//! The two keys a computer proves who it is with, made and used as one.
//!
//! ML-DSA-65 is made to withstand a quantum computer, but it is young and
//! nobody has audited the code for it used here. P-384 would fall to a
//! quantum computer, but has been studied for decades. Both sign and both
//! signatures must check out, so posing as a computer takes breaking both.
//!
//! How the two go together is RFC 10073's MLDSA65-ECDSA-P384-SHA512, byte
//! for byte; its test vector is among the tests.

use anyhow::anyhow;
use graviola::hashing::Sha384;
use graviola::signing::ecdsa::{P384, SigningKey as P384Key, VerifyingKey as P384Public};
use ml_dsa::{MlDsa65, Signature, SigningKey as MlDsaKey, VerifyingKey as MlDsaPublic};
use rand::rngs::SysRng;
use sha2::{Digest, Sha512};

/// Both keys sign these before the message's hash, and ML-DSA takes the
/// second as its context too. So neither signature passes for one made
/// with that key alone, nor the other way round.
const PREFIX: &[u8] = b"CompositeAlgorithmSignatures2025";
const LABEL: &[u8] = b"COMPSIG-MLDSA65-ECDSA-P384-SHA512";

const ML_DSA_PUBLIC: usize = 1952;
const ML_DSA_SIGNATURE: usize = 3309;

// Every part of a key has one length, so what DER puts around them never
// changes either. Both name the algorithm, 1.3.6.1.5.5.7.6.46.
/// Before the two public keys, in a SubjectPublicKeyInfo.
const PUBLIC: [u8; 21] = [
    0x30, 0x82, 0x08, 0x12, 0x30, 0x0a, 0x06, 0x08, 0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x06, 0x2e,
    0x03, 0x82, 0x08, 0x02, 0x00,
];
/// Before ML-DSA's seed, in a PKCS#8 private key.
const PRIVATE: [u8; 19] = [
    0x30, 0x71, 0x02, 0x01, 0x00, 0x30, 0x0a, 0x06, 0x08, 0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x06,
    0x2e, 0x04, 0x60,
];
/// Around P-384's number, which follows the seed as an ECPrivateKey.
const P384_BEFORE: [u8; 7] = [0x30, 0x3e, 0x02, 0x01, 0x01, 0x04, 0x30];
const P384_AFTER: [u8; 9] = [0xa0, 0x07, 0x06, 0x05, 0x2b, 0x81, 0x04, 0x00, 0x22];

pub struct Keys {
    ml_dsa: MlDsaKey<MlDsa65>,
    p384: P384Key<P384>,
}

impl Keys {
    /// Two new ones. Neither may ever be used without the other, or what
    /// that one signs alone could be turned against the pair.
    pub fn generate() -> anyhow::Result<Keys> {
        let failed = |e| anyhow!("could not make keys for this computer: {e}");
        let mut seed = [0u8; 32];
        graviola::random::fill(&mut seed).map_err(failed)?;
        Ok(Keys {
            ml_dsa: MlDsaKey::from_seed(&seed.into()),
            p384: P384Key::generate().map_err(failed)?,
        })
    }

    /// The private keys as `from_der` reads them.
    pub fn to_der(&self) -> Vec<u8> {
        let number = self.p384.private_key.as_bytes();
        let seed = self.ml_dsa.as_seed();
        [&PRIVATE[..], seed, &P384_BEFORE, &number, &P384_AFTER].concat()
    }

    /// None unless `der` is two private keys as `to_der` writes them.
    pub fn from_der(der: &[u8]) -> Option<Keys> {
        let (seed, p384) = der.strip_prefix(&PRIVATE)?.split_first_chunk::<32>()?;
        Some(Keys {
            ml_dsa: MlDsaKey::from_seed(&(*seed).into()),
            p384: P384Key::from_sec1_der(p384).ok()?,
        })
    }

    /// Both public keys, as other computers are shown them.
    pub fn public(&self) -> Vec<u8> {
        let ml_dsa = self.ml_dsa.as_ref().encode();
        let p384 = self.p384.private_key.public_key_uncompressed();
        [&PUBLIC[..], &ml_dsa, &p384].concat()
    }

    /// Both signatures of `message`, ML-DSA's first. None when the system
    /// gives no random numbers.
    pub fn sign(&self, message: &[u8]) -> Option<Vec<u8>> {
        let bound = bound(message);
        let ml_dsa = self.ml_dsa.expanded_key();
        let ml_dsa = ml_dsa.sign_randomized(&bound, LABEL, &mut SysRng).ok()?;
        let mut room = [0u8; 128];
        let p384 = self.p384.sign_asn1::<Sha384>(&[&bound], &mut room).ok()?;
        Some([&ml_dsa.encode()[..], p384].concat())
    }
}

/// Whether the holder of both keys in `public` signed `message` with both.
pub fn signed(public: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let halves = public
        .strip_prefix(&PUBLIC)
        .and_then(|keys| keys.split_at_checked(ML_DSA_PUBLIC))
        .zip(signature.split_at_checked(ML_DSA_SIGNATURE));
    let Some(((ml_dsa, p384), (by_ml_dsa, by_p384))) = halves else {
        return false;
    };
    let bound = bound(message);
    signed_ml_dsa(ml_dsa, &bound, by_ml_dsa) && signed_p384(p384, &bound, by_p384)
}

fn signed_ml_dsa(public: &[u8], bound: &[u8], signature: &[u8]) -> bool {
    let Ok(public) = public.try_into() else {
        return false;
    };
    Signature::<MlDsa65>::try_from(signature)
        .is_ok_and(|s| MlDsaPublic::decode(public).verify_with_context(bound, LABEL, &s))
}

fn signed_p384(public: &[u8], bound: &[u8], signature: &[u8]) -> bool {
    P384Public::<P384>::from_x962_uncompressed(public)
        .is_ok_and(|p| p.verify_asn1::<Sha384>(&[bound], signature).is_ok())
}

/// What both keys sign for `message`. The zero is the length of a context,
/// which TLS gives none of.
fn bound(message: &[u8]) -> Vec<u8> {
    [PREFIX, LABEL, &[0], &Sha512::digest(message)].concat()
}

#[cfg(test)]
#[path = "keys_tests.rs"]
pub(crate) mod tests;
