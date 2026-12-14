use super::*;
use crate::identity::tests::halves;
use crate::net::older_support::Older;
use rustls::{CipherSuite, HandshakeKind, NamedGroup};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
use tokio_rustls::{TlsAcceptor, TlsConnector, client, server};

fn identity() -> (tempfile::TempDir, Identity) {
    let dir = tempfile::tempdir().unwrap();
    let id = Identity::load_or_create(dir.path()).unwrap();
    (dir, id)
}

type Ends = (
    server::TlsStream<DuplexStream>,
    client::TlsStream<DuplexStream>,
);

/// Runs a handshake over an in-memory pipe, then sends a byte each way.
async fn connect(server: &Arc<ServerConfig>, client: &Arc<ClientConfig>) -> Result<Ends, String> {
    let (c, s) = tokio::io::duplex(64 * 1024);
    let acceptor = TlsAcceptor::from(server.clone());
    let connector = TlsConnector::from(client.clone());
    let name = ServerName::try_from(SERVER_NAME).unwrap();
    let (srv, cli) = tokio::join!(acceptor.accept(s), connector.connect(name, c));
    let (mut srv, mut cli) = match (srv, cli) {
        (Ok(s), Ok(c)) => (s, c),
        (s, c) => return Err(format!("server {:?} client {:?}", s.err(), c.err())),
    };
    // TLS 1.3 client auth is only checked once the server reads, and what
    // the server sends after the handshake once the client does.
    let mut b = [0u8; 1];
    cli.write_all(b"x").await.map_err(|e| e.to_string())?;
    cli.flush().await.map_err(|e| e.to_string())?;
    srv.read_exact(&mut b).await.map_err(|e| e.to_string())?;
    srv.write_all(b"x").await.map_err(|e| e.to_string())?;
    srv.flush().await.map_err(|e| e.to_string())?;
    cli.read_exact(&mut b).await.map_err(|e| e.to_string())?;
    Ok((srv, cli))
}

/// Ok carries the fingerprints each side saw for the other.
async fn handshake(server: ServerConfig, client: ClientConfig) -> Result<(String, String), String> {
    let (srv, cli) = connect(&Arc::new(server), &Arc::new(client)).await?;
    let seen_by_server = peer_fingerprint(srv.get_ref().1.peer_certificates()).unwrap();
    let seen_by_client = peer_fingerprint(cli.get_ref().1.peer_certificates()).unwrap();
    Ok((seen_by_server, seen_by_client))
}

#[tokio::test]
async fn any_two_computers_complete_the_handshake() {
    let ((_d1, a), (_d2, b)) = (identity(), identity());
    let (srv_saw, cli_saw) = handshake(server_config(&b).unwrap(), client_config(&a).unwrap())
        .await
        .unwrap();
    assert_eq!(srv_saw, a.fingerprint());
    assert_eq!(cli_saw, b.fingerprint());
}

/// What a forger sends, made from the victim's own signature of the
/// handshake and the forger's.
type Forgery = fn(&[u8], &[u8]) -> Vec<u8>;

/// Shows the victim's keys without holding them both.
struct Forger {
    victim: Identity,
    thief: Identity,
    forgery: Forgery,
    scheme: SignatureScheme,
}

impl std::fmt::Debug for Forger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a forger")
    }
}

impl SigningKey for Forger {
    fn choose_scheme(&self, _: &[SignatureScheme]) -> Option<Box<dyn Signer>> {
        Some(Box::new(Forger {
            victim: self.victim.clone(),
            thief: self.thief.clone(),
            forgery: self.forgery,
            scheme: self.scheme,
        }))
    }

    fn algorithm(&self) -> SignatureAlgorithm {
        SignatureAlgorithm::Unknown(0)
    }
}

impl Signer for Forger {
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, Error> {
        let (victim, thief) = (self.victim.sign(message), self.thief.sign(message));
        Ok((self.forgery)(&victim.unwrap(), &thief.unwrap()))
    }

    fn scheme(&self) -> SignatureScheme {
        self.scheme
    }
}

/// How `a` and a forger posing as the victim get on, when the forger calls
/// and when it answers.
async fn both_ways(forgery: Forgery, scheme: SignatureScheme) -> [Result<(), String>; 2] {
    let ((_d1, victim), (_d2, thief), (_d3, a)) = (identity(), identity(), identity());
    let public = CertificateDer::from(victim.public().to_vec());
    let forger = Forger {
        victim: victim.clone(),
        thief,
        forgery,
        scheme,
    };
    let posing = Arc::new(CertifiedKey::new(vec![public], Arc::new(forger)));
    let calling = client_config_for(posing.clone()).unwrap();
    let answering = server_config_for(posing).unwrap();
    let called = handshake(server_config(&a).unwrap(), calling).await;
    let answered = handshake(answering, client_config(&a).unwrap()).await;
    [
        called.map(|(saw, _)| assert_eq!(saw, victim.fingerprint())),
        answered.map(|(_, saw)| assert_eq!(saw, victim.fingerprint())),
    ]
}

/// Whoever breaks one of the two keys, or leaves one out, is refused both
/// when it calls and when it is called.
#[tokio::test]
async fn both_signatures_are_needed_whoever_calls() {
    // With both right it passes, so it is the forgeries that fail below.
    for way in both_ways(|real, _| real.to_vec(), BOTH_KEYS).await {
        way.unwrap();
    }
    let forgeries: [(&str, Forgery); 6] = [
        ("no ML-DSA signature", |real, _| halves(real).1.to_vec()),
        ("no P-384 signature", |real, _| halves(real).0.to_vec()),
        ("a wrong ML-DSA signature", |real, thief| {
            [halves(thief).0, halves(real).1].concat()
        }),
        ("a wrong P-384 signature", |real, thief| {
            [halves(real).0, halves(thief).1].concat()
        }),
        ("two wrong signatures", |_, thief| thief.to_vec()),
        ("no signature", |_, _| Vec::new()),
    ];
    for (what, forgery) in forgeries {
        for (way, how) in both_ways(forgery, BOTH_KEYS).await.iter().zip(WAYS) {
            let err = way.as_ref().expect_err(what);
            assert!(err.contains("BadSignature"), "{what}, {how}: {err}");
            // That would pass for an older version of the app (`older`).
            assert!(!err.contains("HandshakeFailure"), "{what}, {how}: {err}");
        }
    }
}

const WAYS: [&str; 2] = ["calling", "answering"];

/// TLS has names for a signature by either key alone too.
#[tokio::test]
async fn one_key_signing_under_its_own_name_is_refused_whoever_calls() {
    let alone: [(SignatureScheme, Forgery); 2] = [
        (SignatureScheme::ML_DSA_65, |real, _| halves(real).0.into()),
        (SignatureScheme::ECDSA_NISTP384_SHA384, |real, _| {
            halves(real).1.into()
        }),
    ];
    for (scheme, forgery) in alone {
        for (way, how) in both_ways(forgery, scheme).await.iter().zip(WAYS) {
            let err = way.as_ref().expect_err(how);
            assert!(err.contains("Unadvertised"), "{scheme:?}, {how}: {err}");
        }
    }
}

/// Resuming would take no signature.
#[tokio::test]
async fn a_second_connection_proves_everything_again() {
    let ((_d1, a), (_d2, b)) = (identity(), identity());
    let server = Arc::new(server_config(&b).unwrap());
    let client = Arc::new(client_config(&a).unwrap());
    for _ in 0..2 {
        let (srv, cli) = connect(&server, &client).await.unwrap();
        assert_eq!(srv.get_ref().1.handshake_kind(), Some(HandshakeKind::Full));
        assert_eq!(cli.get_ref().1.handshake_kind(), Some(HandshakeKind::Full));
    }
}

/// Both must hold, or recorded traffic could be read one day by whoever has
/// a quantum computer.
#[tokio::test]
async fn computers_agree_on_keys_with_ml_kem_and_encrypt_with_aes_256() {
    let ((_d1, a), (_d2, b)) = (identity(), identity());
    let (server, client) = (server_config(&b).unwrap(), client_config(&a).unwrap());
    let (server, client) = connect(&Arc::new(server), &Arc::new(client)).await.unwrap();
    let (server, client) = (server.get_ref().1, client.get_ref().1);
    for group in [
        server.negotiated_key_exchange_group(),
        client.negotiated_key_exchange_group(),
    ] {
        assert_eq!(group.unwrap().name(), NamedGroup::X25519MLKEM768);
    }
    for suite in [
        server.negotiated_cipher_suite(),
        client.negotiated_cipher_suite(),
    ] {
        assert_eq!(
            suite.unwrap().suite(),
            CipherSuite::TLS13_AES_256_GCM_SHA384
        );
    }
}

/// With a way to fall back to, a connection could be made without the
/// post-quantum one, or with one key alone, and nobody would know.
#[tokio::test]
async fn an_older_version_is_refused_whoever_calls() {
    let (_d, new) = identity();
    for older in Older::ALL {
        let why = match older {
            Older::Classical => "NoKxGroupsInCommon",
            Older::CertificateWithMlKem => "IncorrectCertificateTypeExtension",
        };
        let called = handshake(server_config(&new).unwrap(), older.calls()).await;
        let err = called.unwrap_err();
        assert!(err.contains(why), "{older:?}: {err}");
        let answered = handshake(older.answers(), client_config(&new).unwrap()).await;
        let err = answered.unwrap_err();
        assert!(err.contains(why), "{older:?}: {err}");
        // Two of them still understand each other, so it's these rules
        // alone that keep them out.
        handshake(older.answers(), older.calls()).await.unwrap();
    }
}
