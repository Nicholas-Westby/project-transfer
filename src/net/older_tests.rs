use crate::net::older_support::Older;
use crate::net::test_support::{addr, laptop, shared};
use crate::net::{Connection, NetEvent, OlderVersion, Place, serve, tls};
use rustls::pki_types::ServerName;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsConnector;

const WHY: &str = "most likely runs an older version of Project Transfer, which can't connect to \
                   this one. Update Project Transfer on that computer.";

#[tokio::test]
async fn calling_an_older_version_says_to_update_it() {
    for older in Older::ALL {
        let dir = tempfile::tempdir().unwrap();
        let (s, _rx) = shared(dir.path());
        let at = older.listens().await;
        let err = Connection::open(at, &s).await.err().unwrap();
        assert_eq!(format!("{err:#}"), format!("{at} {WHY}"), "{older:?}");
        // Its user fixes it there.
        assert_eq!(Place::of(&err), Place::Peer);
        // A paired computer by its name.
        let err = Connection::open_peer(at, &s, &laptop())
            .await
            .err()
            .unwrap();
        assert!(err.is::<OlderVersion>());
        assert_eq!(format!("{err:#}"), format!("Laptop {WHY}"));
    }
}

/// Calls `at` as an older version would, and returns what it hears.
async fn call_as(older: Older, at: SocketAddr) -> String {
    let tcp = TcpStream::connect(at).await.unwrap();
    let name = ServerName::try_from(tls::SERVER_NAME).unwrap();
    let called = TlsConnector::from(Arc::new(older.calls())).connect(name, tcp);
    called.await.unwrap_err().to_string()
}

#[tokio::test]
async fn a_call_from_an_older_version_is_told_of_once_for_each_address() {
    for (paired, older) in [
        (false, Older::Classical),
        (true, Older::Classical),
        (true, Older::CertificateWithMlKem),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (s, mut rx) = shared(dir.path());
        if paired {
            let mut peer = laptop();
            // The port it listens on, not the one it calls from.
            peer.last_address = Some(addr("127.0.0.1:47820"));
            s.peers.write().await.push(peer);
        }
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let at = listener.local_addr().unwrap();
        tokio::spawn(serve(s, listener));
        // Something else that calls and leaves is none of it.
        let mut other = TcpStream::connect(at).await.unwrap();
        other.write_all(b"GET / HTTP/1.1\r\n\r\n").await.unwrap();
        drop(other);
        for _ in 0..3 {
            let heard = call_as(older, at).await;
            assert!(heard.contains("HandshakeFailure"), "{heard}");
        }
        let told = tokio::time::timeout(Duration::from_secs(10), rx.recv()).await;
        let Ok(Some(NetEvent::Refused { peer_name, reason })) = told else {
            panic!("nobody was told");
        };
        let who = match paired {
            true => "Laptop (127.0.0.1)",
            false => "a computer at 127.0.0.1",
        };
        assert_eq!(peer_name, who);
        assert_eq!(reason, format!("it {WHY}"));
        // The three calls have ended, and no more is said of them.
        let more = tokio::time::timeout(Duration::from_millis(200), rx.recv()).await;
        assert!(more.is_err(), "{more:?}");
    }
}
