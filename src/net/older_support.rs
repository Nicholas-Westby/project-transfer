//! Older versions of the app as far as TLS goes, for the tests.

use super::tls;
use crate::identity::tests::{OLDER_CERT, OLDER_KEY};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{
    ClientConfig, DigitallySignedStruct, DistinguishedName, Error, ServerConfig, SignatureScheme,
};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use tokio_rustls::TlsAcceptor;

/// All of them showed a certificate with one P-256 key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Older {
    /// Until protocol 5: nothing in it withstands a quantum computer.
    Classical,
    /// The first builds of protocol 6, which agreed on keys with ML-KEM
    /// already. None was released, but some computers may run one.
    CertificateWithMlKem,
}

impl Older {
    pub(crate) const ALL: [Older; 2] = [Older::Classical, Older::CertificateWithMlKem];

    fn provider(self) -> Arc<CryptoProvider> {
        use rustls_graviola::kx::{P256, P384, X25519};
        match self {
            Older::Classical => Arc::new(CryptoProvider {
                kx_groups: vec![&X25519, &P256, &P384],
                ..rustls_graviola::default_provider()
            }),
            Older::CertificateWithMlKem => tls::provider(),
        }
    }

    pub(crate) fn calls(self) -> ClientConfig {
        ClientConfig::builder_with_provider(self.provider())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AnyCert))
            .with_client_auth_cert(vec![OLDER_CERT.into()], key())
            .unwrap()
    }

    pub(crate) fn answers(self) -> ServerConfig {
        ServerConfig::builder_with_provider(self.provider())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_client_cert_verifier(Arc::new(AnyCert))
            .with_single_cert(vec![OLDER_CERT.into()], key())
            .unwrap()
    }

    /// Answers calls at the address returned. Call it within the runtime it
    /// is to run on.
    pub(crate) async fn listens(self) -> SocketAddr {
        let acceptor = TlsAcceptor::from(Arc::new(self.answers()));
        let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                let _ = acceptor.accept(tcp).await;
            }
        });
        addr
    }
}

fn key() -> PrivateKeyDer<'static> {
    PrivateKeyDer::Pkcs8(OLDER_KEY.into())
}

/// As those versions took any certificate and checked whose it was after.
#[derive(Debug)]
struct AnyCert;

impl AnyCert {
    fn check(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        let known = rustls_graviola::default_provider().signature_verification_algorithms;
        verify_tls13_signature(message, cert, dss, &known)
    }

    fn schemes(&self) -> Vec<SignatureScheme> {
        rustls_graviola::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

impl ServerCertVerifier for AnyCert {
    fn verify_server_cert(
        &self,
        _cert: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.check(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.check(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.schemes()
    }
}

impl ClientCertVerifier for AnyCert {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        _cert: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, Error> {
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.check(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.check(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.schemes()
    }
}
