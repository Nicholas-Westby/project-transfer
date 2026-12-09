use super::*;
use crate::control::http::Request;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

const FILE_HERE: &str = "/home/me/.local/share/Project Transfer/control-api.json";

fn access() -> Access {
    Access {
        token: TOKEN.into(),
        port: 47821,
        file: FILE_HERE.into(),
        told_at: Default::default(),
    }
}

/// Anything on this computer can call without the token, as often as it
/// likes. Said each time, it would crowd everything else out of view.
#[test]
fn a_program_turned_away_is_worth_telling_the_user_once_in_a_while() {
    let access = access();
    let start = std::time::Instant::now();
    let after = |seconds| start + std::time::Duration::from_secs(seconds);
    assert!(access.worth_telling(start));
    assert!(!access.worth_telling(after(1)));
    assert!(!access.worth_telling(after(59)));
    assert!(access.worth_telling(after(61)));
    assert!(!access.worth_telling(after(62)));
}

fn request(headers: &[(&str, &str)]) -> Request {
    let mut raw = String::from("GET /v1/commands HTTP/1.1\r\n");
    for (name, value) in headers {
        raw.push_str(&format!("{name}: {value}\r\n"));
    }
    Request::parse(&raw).unwrap()
}

fn turned_away(headers: &[(&str, &str)], token: bool) -> Option<(u16, String)> {
    let reply = access().check(&request(headers), token).err()?;
    let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
    Some((reply.status, body["error"].as_str().unwrap().to_string()))
}

#[test]
fn a_call_with_the_token_to_this_computers_own_address_is_let_in() {
    let bearer = format!("Bearer {TOKEN}");
    for host in ["127.0.0.1:47821", "localhost:47821", "LocalHost:47821"] {
        let headers = [("Host", host), ("Authorization", bearer.as_str())];
        assert_eq!(turned_away(&headers, true), None, "{host}");
    }
    // The help needs no token: it says where the token is.
    assert_eq!(turned_away(&[("Host", "127.0.0.1:47821")], false), None);
}

#[test]
fn a_call_without_the_right_token_is_turned_away() {
    let host = ("Host", "127.0.0.1:47821");
    let wrong = format!("Bearer {}", TOKEN.replace('0', "1"));
    let cases: [&[(&str, &str)]; 5] = [
        &[host],
        &[host, ("Authorization", wrong.as_str())],
        &[host, ("Authorization", TOKEN)],
        &[host, ("Authorization", "Bearer ")],
        &[host, ("Authorization", "Basic abc")],
    ];
    for headers in cases {
        let (status, why) = turned_away(headers, true).expect("let in");
        assert_eq!(status, 401, "{headers:?}");
        assert!(why.contains("Authorization: Bearer"), "{why}");
        assert!(why.contains(FILE_HERE), "where the token is: {why}");
        assert!(!why.contains(TOKEN), "the answer gives the token away");
    }
}

/// A web page can make a browser call this computer under a name of the
/// page's own choosing, or straight from a script.
#[test]
fn a_call_a_web_page_could_have_made_is_turned_away() {
    let bearer = format!("Bearer {TOKEN}");
    let auth = ("Authorization", bearer.as_str());
    let cases: [&[(&str, &str)]; 9] = [
        &[auth],
        &[("Host", "evil.example:47821"), auth],
        &[("Host", "127.0.0.1:1234"), auth],
        &[("Host", "127.0.0.1.evil.example:47821"), auth],
        // Names that are this computer's, but not the API's address.
        &[("Host", "127.0.0.1"), auth],
        &[("Host", "127.0.0.1.:47821"), auth],
        &[("Host", "[::1]:47821"), auth],
        &[("Host", "0.0.0.0:47821"), auth],
        &[
            ("Host", "127.0.0.1:47821"),
            ("Origin", "https://evil.example"),
            auth,
        ],
    ];
    for headers in cases {
        let (status, _) = turned_away(headers, true).expect("let in");
        assert_eq!(status, 403, "{headers:?}");
        // Whether or not the route wants a token.
        assert!(turned_away(headers, false).is_some(), "{headers:?}");
    }
}

#[test]
fn tokens_are_long_random_and_compared_whole() {
    let (a, b) = (new_token(), new_token());
    assert_eq!(a.len(), 64);
    assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(a, b);
    assert!(same(&a, &a.clone()));
    assert!(!same(&a, &b));
    assert!(!same(&a, &a[..63]));
    assert!(!same("", &a));
}

/// A token sent to whatever answered at an old address, or read by a
/// program that has since gone, must open nothing later.
#[test]
fn each_start_writes_a_new_token_where_only_this_user_reads_it() {
    let dir = tempfile::tempdir().unwrap();
    let first = Access::at(dir.path(), 47821).unwrap();
    let file = dir.path().join(FILE);
    assert_eq!(first.file, file);
    let read = || -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap()
    };
    assert_eq!(read()["url"], "http://127.0.0.1:47821");
    assert_eq!(read()["token"], first.token.as_str());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "only this user reads the token");
    }
    // Started again, on another port this time.
    let second = Access::at(dir.path(), 50123).unwrap();
    assert_ne!(second.token, first.token, "the old token still opens it");
    assert_eq!(read()["url"], "http://127.0.0.1:50123");
    assert_eq!(read()["token"], second.token.as_str());
    // Off, there is no address left to send a token to.
    forget(dir.path());
    assert!(!file.exists());
    forget(dir.path());
}
