//! TLS configs that accept any computer's keys during the handshake. Trust
//! comes afterwards, from comparing the peer's fingerprint with the stored
//! one, but both handshake signatures are checked, so the peer must hold
//! both of the keys it shows.
//!
//! It shows them bare (RFC 7250). A certificate around them would only say
//! whose they are, which is what pairing settles.

use crate::identity::{Identity, fingerprint_of, signed};
use anyhow::Context;
use rustls::client::AlwaysResolvesClientRawPublicKeys;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::AlwaysResolvesServerRawPublicKeys;
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::sign::{CertifiedKey, Signer, SigningKey};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, DistinguishedName, Error,
    PeerIncompatible, PeerMisbehaved, ServerConfig, SignatureAlgorithm, SignatureScheme,
};
use std::sync::Arc;

/// No certificate names anyone, so this only has to be well formed.
pub const SERVER_NAME: &str = "project-transfer";

/// How TLS names a signature made with both keys. What the standard will
/// call it (draft-ietf-tls-composite-mldsa) has no number yet, so this one
/// is from those left for private use, and the only one any version knows.
const BOTH_KEYS: SignatureScheme = SignatureScheme::Unknown(0xfe2e);

/// How computers talk to each other: they agree on keys with X25519 and
/// ML-KEM-768 together, so reading a recorded connection takes breaking both,
/// and the second is made to withstand a quantum computer. Nothing classical
/// is offered beside it, so no connection is ever made without it; a version
/// of the app from before this is turned away (`older`).
///
/// They encrypt with AES-256, which Graviola's own choice puts after AES-128.
pub(super) fn provider() -> Arc<CryptoProvider> {
    Arc::new(CryptoProvider {
        cipher_suites: vec![rustls_graviola::suites::TLS13_AES_256_GCM_SHA384],
        kx_groups: vec![rustls_graviola::kx::X25519MLKEM768],
        ..rustls_graviola::default_provider()
    })
}

pub fn server_config(id: &Identity) -> anyhow::Result<ServerConfig> {
    server_config_for(shown(id))
}

fn server_config_for(own: Arc<CertifiedKey>) -> anyhow::Result<ServerConfig> {
    let mut config = ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_client_cert_verifier(Arc::new(AnyKeys))
        .with_cert_resolver(Arc::new(AlwaysResolvesServerRawPublicKeys::new(own)));
    // A caller that could pick up where an earlier connection left off
    // would sign nothing.
    config.send_tls13_tickets = 0;
    Ok(config)
}

pub fn client_config(id: &Identity) -> anyhow::Result<ClientConfig> {
    client_config_for(shown(id))
}

fn client_config_for(own: Arc<CertifiedKey>) -> anyhow::Result<ClientConfig> {
    Ok(ClientConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AnyKeys))
        .with_client_cert_resolver(Arc::new(AlwaysResolvesClientRawPublicKeys::new(own))))
}

/// The fingerprint of the keys the peer proved it holds.
pub fn peer_fingerprint(shown: Option<&[CertificateDer<'_>]>) -> anyhow::Result<String> {
    let public = shown
        .and_then(|s| s.first())
        .context("the other computer did not show its keys")?;
    Ok(fingerprint_of(public))
}

/// rustls keeps public keys where certificates would go.
fn shown(id: &Identity) -> Arc<CertifiedKey> {
    let public = CertificateDer::from(id.public().to_vec());
    Arc::new(CertifiedKey::new(vec![public], Arc::new(Own(id.clone()))))
}

/// Signs handshakes with this computer's keys.
struct Own(Identity);

impl std::fmt::Debug for Own {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("this computer's keys")
    }
}

impl SigningKey for Own {
    fn choose_scheme(&self, offered: &[SignatureScheme]) -> Option<Box<dyn Signer>> {
        let known = offered.contains(&BOTH_KEYS);
        known.then(|| Box::new(Own(self.0.clone())) as Box<dyn Signer>)
    }

    /// Only TLS 1.2 goes by it.
    fn algorithm(&self) -> SignatureAlgorithm {
        SignatureAlgorithm::Unknown(0)
    }
}

impl Signer for Own {
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, Error> {
        self.0.sign(message).ok_or(Error::FailedToGetRandomBytes)
    }

    fn scheme(&self) -> SignatureScheme {
        BOTH_KEYS
    }
}

/// Takes anyone's keys, as long as both signed the handshake.
#[derive(Debug)]
struct AnyKeys;

impl AnyKeys {
    fn check(
        &self,
        message: &[u8],
        public: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        if dss.scheme != BOTH_KEYS {
            return Err(PeerMisbehaved::SignedHandshakeWithUnadvertisedSigScheme.into());
        }
        if !signed(public, message, dss.signature()) {
            return Err(CertificateError::BadSignature.into());
        }
        Ok(HandshakeSignatureValid::assertion())
    }
}

/// Never asked for: both configs take TLS 1.3 only.
fn no_tls12() -> Result<HandshakeSignatureValid, Error> {
    Err(PeerIncompatible::Tls12NotOfferedOrEnabled.into())
}

impl ServerCertVerifier for AnyKeys {
    fn verify_server_cert(
        &self,
        _public: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _public: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        no_tls12()
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        public: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.check(message, public, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![BOTH_KEYS]
    }

    fn requires_raw_public_keys(&self) -> bool {
        true
    }
}

impl ClientCertVerifier for AnyKeys {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        _public: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, Error> {
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _public: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        no_tls12()
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        public: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.check(message, public, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![BOTH_KEYS]
    }

    fn requires_raw_public_keys(&self) -> bool {
        true
    }
}

#[cfg(test)]
#[path = "tls_tests.rs"]
mod tests;
