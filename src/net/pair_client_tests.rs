//! The asking side of a pairing, against a pretend computer over a stream
//! in memory.

use super::*;
use crate::net::test_support::{addr, shared};
use tokio::io::duplex;

#[tokio::test]
async fn a_computer_that_quits_before_the_last_word_did_not_finish_pairing() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _rx) = shared(dir.path());
    let (ours, mut theirs) = duplex(64 * 1024);
    tokio::spawn(async move {
        let accepted = Response::PairResult {
            accepted: true,
            granted: Permissions::default(),
        };
        write_msg(&mut theirs, &accepted).await.unwrap();
        let _: Request = read_msg(&mut theirs).await.unwrap();
    });
    let mut conn = Connection {
        stream: Box::new(ours),
        addr: addr("10.20.30.1:47820"),
        via: None,
        called_back: false,
        peer_id: uuid::Uuid::new_v4(),
        peer_name: "Studio".into(),
        peer_fingerprint: "ab".repeat(48),
        peer_os: None,
    };
    let started = PairStarted {
        code: "123456".into(),
        offered: Permissions::default(),
    };
    let paired = pair_finish(&mut conn, &s, started, async { true }, || {}).await;
    assert_eq!(
        format!("{:#}", paired.unwrap_err()),
        "Studio did not finish pairing. Pair again: The other computer closed the connection"
    );
}
