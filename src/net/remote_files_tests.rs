//! The asker and a host session over an in-memory pipe, with the test as
//! the host's core: what reaches the host of files that change on the way.

use super::*;
use crate::input_types::{InputType, TypedInput};
use crate::model::{Peer, Permissions};
use crate::net::NetEvent;
use crate::net::server::{Side, session};
use crate::net::test_support::{addr, shared};
use crate::protocol::SentFile;
use crate::protocol::{PROTOCOL_VERSION, read_msg, write_msg};
use crate::run_files::{self, Local, Origin, Store, file_inputs};

/// Whether the host's core is asked to start a run whose file was `before`
/// when looked at and `after` when sent, and what the asker said.
/// None when it never was; else the files it was asked to start it with.
async fn sent_after_change(before: &[u8], after: &[u8]) -> (String, Option<Option<Vec<SentFile>>>) {
    let dir = tempfile::tempdir().unwrap();
    let (s, mut events) = shared(dir.path());
    let laptop = uuid::Uuid::new_v4();
    s.peers.write().await.push(Peer {
        id: laptop,
        name: "Laptop".into(),
        fingerprint: "ff".into(),
        allows: Permissions::default(),
        granted: Permissions::default(),
        last_address: None,
        via: None,
    });
    let (mut to, mut from) = tokio::io::duplex(64 * 1024);
    tokio::spawn(async move {
        let _ = session(
            &s,
            Side::Direct,
            &mut from,
            "ff".into(),
            addr("127.0.0.1:1"),
        )
        .await;
    });
    let hello = Request::Hello {
        id: laptop,
        name: "Laptop".into(),
        version: PROTOCOL_VERSION,
        port: 0,
        addrs: vec![],
        via: None,
    };
    write_msg(&mut to, &hello).await.unwrap();
    let _: Response = read_msg(&mut to).await.unwrap();

    let file = dir.path().join("pr.md");
    std::fs::write(&file, before).unwrap();
    let local = Local {
        var: "INPUT_BODY".into(),
        path: file.clone(),
        name: "pr.md".into(),
        size: before.len() as u64,
    };
    std::fs::write(&file, after).unwrap();

    // The host's core: room for the file, then note whether it is asked to
    // start the run.
    let store = Store::open(&dir.path().join("host-home"));
    let typed = TypedInput {
        var: "INPUT_BODY".into(),
        kind: InputType::builtin("file"),
    };
    let inputs = file_inputs("cat \"$INPUT_BODY\"", &[typed]);
    let core = tokio::spawn(async move {
        loop {
            let ev = tokio::time::timeout(Duration::from_secs(3), events.recv()).await;
            match ev {
                Ok(Some(NetEvent::RunFiles(ask))) => {
                    let room = store.room(&inputs, &ask.files, "Desk", Origin::Afar);
                    let _ = ask.reply.send(room.map_err(|p| run_files::said(&p)));
                }
                Ok(Some(NetEvent::RunRemote(ask))) => {
                    return Some(ask.files.as_ref().map(|f| f.files().to_vec()));
                }
                Ok(Some(_)) => continue,
                Ok(None) | Err(_) => return None,
            }
        }
    });

    let mut conn = Connection {
        stream: Box::new(to),
        addr: addr("10.20.30.1:47820"),
        via: None,
        called_back: false,
        peer_id: uuid::Uuid::new_v4(),
        peer_name: "Desk".into(),
        peer_fingerprint: "ab".repeat(48),
        peer_os: None,
    };
    let id = uuid::Uuid::from_u128(1);
    let run = RunOf {
        project: id,
        command: id,
        chain: None,
        inputs: vec![("INPUT_BODY".to_string(), String::new())],
    };
    let ended = conn.follow_run(&run, &[local], |_| {}).await;
    let why = format!("{:#}", ended.unwrap_err());
    // Hang up, as the asker's caller does when the run fails.
    drop(conn);
    (why, core.await.unwrap())
}

/// The asker says the command didn't run, so the host must not run it:
/// the last of the bytes it was promised goes only once every file is
/// known to end where it was said to.
#[tokio::test]
async fn a_file_that_grew_on_the_way_is_never_run_with() {
    for (before, after) in [(&b"abcd"[..], &b"abcdEFGH"[..]), (b"", b"grew")] {
        let (why, asked) = sent_after_change(before, after).await;
        assert!(why.contains("changed while it was sent"), "{why}");
        assert_eq!(asked, None, "{before:?} became {after:?}");
    }
}
