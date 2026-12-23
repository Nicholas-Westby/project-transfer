use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};

/// A server end that reads one request, and the client end to drive it.
fn served() -> (
    tokio::task::JoinHandle<Result<Request, Reply>>,
    DuplexStream,
) {
    let (mut server, client) = tokio::io::duplex(64 * 1024);
    let read = tokio::spawn(async move {
        let got = read(&mut server).await;
        // Kept open, as a real server would while it works on an answer.
        if got.is_ok() {
            std::mem::forget(server);
        }
        got
    });
    (read, client)
}

async fn asked(raw: &str) -> Result<Request, Reply> {
    let (read, mut client) = served();
    client.write_all(raw.as_bytes()).await.unwrap();
    read.await.unwrap()
}

fn said(reply: &Reply) -> (u16, String) {
    let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
    (reply.status, body["error"].as_str().unwrap().to_string())
}

#[tokio::test]
async fn a_request_is_read_with_its_headers_and_body() {
    let (read, mut client) = served();
    let head = "POST /v1/run?x=1 HTTP/1.1\r\nHost: 127.0.0.1:47821\r\n\
                AUTHORIZATION: Bearer abc\r\nContent-Length: 10\r\n\r\n";
    // In pieces, as a network delivers it.
    client.write_all(&head.as_bytes()[..20]).await.unwrap();
    client.flush().await.unwrap();
    tokio::task::yield_now().await;
    client.write_all(&head.as_bytes()[20..]).await.unwrap();
    client.write_all(b"{\"a\":").await.unwrap();
    tokio::task::yield_now().await;
    client.write_all(b"\"b\"} ").await.unwrap();
    let req = read.await.unwrap().unwrap();
    assert_eq!(
        (req.method.as_str(), req.path.as_str(), req.query.as_str()),
        ("POST", "/v1/run", "x=1")
    );
    assert_eq!(req.header("host"), Some("127.0.0.1:47821"));
    assert_eq!(req.header("Authorization"), Some("Bearer abc"));
    assert_eq!(req.header("origin"), None);
    assert_eq!(req.body, b"{\"a\":\"b\"} ");
}

#[tokio::test]
async fn a_request_without_a_body_needs_no_length() {
    let req = asked("GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .await
        .unwrap();
    assert_eq!((req.method.as_str(), req.path.as_str()), ("GET", "/"));
    assert!(req.body.is_empty());
}

/// A request typed by hand, into `nc` say, ends its lines with a line
/// feed alone. Unread, it would wait out its time for an end that is there.
#[tokio::test]
async fn lines_that_end_in_a_bare_line_feed_are_read_too() {
    let req = asked("GET /v1/help HTTP/1.1\nHost: localhost\n\n")
        .await
        .unwrap();
    assert_eq!(
        (req.method.as_str(), req.path.as_str()),
        ("GET", "/v1/help")
    );
    assert_eq!(req.header("host"), Some("localhost"));
    let mixed = "POST /v1/run HTTP/1.1\nHost: localhost\r\nContent-Length: 2\n\n{}";
    assert_eq!(asked(mixed).await.unwrap().body, b"{}");
    // A blank line in the body ends nothing.
    let body = "POST /v1/run HTTP/1.1\r\nContent-Length: 4\r\n\r\n{\n\n}";
    assert_eq!(asked(body).await.unwrap().body, b"{\n\n}");
}

#[tokio::test]
async fn a_client_waiting_for_the_go_ahead_gets_it_before_it_sends_the_body() {
    let (read, mut client) = served();
    let head = "POST /v1/run HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\n\
                Expect: 100-continue\r\n\r\n";
    client.write_all(head.as_bytes()).await.unwrap();
    let mut go = [0u8; 25];
    client.read_exact(&mut go).await.unwrap();
    assert_eq!(&go, b"HTTP/1.1 100 Continue\r\n\r\n");
    client.write_all(b"{}").await.unwrap();
    assert_eq!(read.await.unwrap().unwrap().body, b"{}");
}

#[tokio::test]
async fn what_cannot_be_read_is_answered_with_why() {
    let cases = [
        ("nonsense\r\n\r\n", 400, "isn't an HTTP request"),
        (
            "POST /v1/run HTTP/1.1\r\nContent-Length: many\r\n\r\n",
            400,
            "Content-Length",
        ),
        (
            "POST /v1/run HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n",
            411,
            "Content-Length",
        ),
        (
            "POST /v1/run HTTP/1.1\r\nContent-Length: 1048577\r\n\r\n",
            413,
            "1 MiB",
        ),
    ];
    for (raw, status, part) in cases {
        let reply = asked(raw).await.unwrap_err();
        let (got, why) = said(&reply);
        assert_eq!(got, status, "{raw}");
        assert!(why.contains(part), "{raw}: {why}");
    }
}

#[tokio::test]
async fn headers_without_end_are_not_read_forever() {
    let (read, mut client) = served();
    let line = format!("X-Filler: {}\r\n", "x".repeat(1000));
    client.write_all(b"GET / HTTP/1.1\r\n").await.unwrap();
    let mut sent = 0;
    // The server gives up, after which writes may fail.
    while sent < 64 * 1024 && client.write_all(line.as_bytes()).await.is_ok() {
        sent += line.len();
    }
    let (status, why) = said(&read.await.unwrap().unwrap_err());
    assert_eq!(status, 431);
    assert!(why.contains("16 KiB"), "{why}");
}

#[tokio::test]
async fn a_client_that_leaves_early_is_no_request() {
    let (read, mut client) = served();
    client.write_all(b"GET / HT").await.unwrap();
    drop(client);
    let reply = read.await.unwrap().unwrap_err();
    assert_eq!(reply.status, 400);
}

#[tokio::test]
async fn a_reply_says_what_it_is_how_long_and_that_it_is_the_last() {
    let (mut server, mut client) = tokio::io::duplex(4096);
    let reply = Reply::json(200, &serde_json::json!({ "ok": true }));
    write(&mut server, &reply, false).await.unwrap();
    drop(server);
    let mut got = String::new();
    client.read_to_string(&mut got).await.unwrap();
    let (head, body) = got.split_once("\r\n\r\n").unwrap();
    assert_eq!(body, "{\"ok\":true}\n");
    let mut lines = head.lines();
    assert_eq!(lines.next(), Some("HTTP/1.1 200 OK"));
    let headers: Vec<&str> = lines.collect();
    assert!(
        headers.contains(&"Content-Type: application/json"),
        "{head}"
    );
    assert!(headers.contains(&"Content-Length: 12"), "{head}");
    assert!(headers.contains(&"Connection: close"), "{head}");
    // Nothing that would let a web page read the answer.
    assert!(!head.to_lowercase().contains("access-control"), "{head}");
}

/// A client that keeps to HTTP waits as long as `Retry-After` says before
/// it tries again, without reading the body.
#[tokio::test]
async fn a_reply_to_come_back_later_says_when_in_a_header_too() {
    let (mut server, mut client) = tokio::io::duplex(4096);
    let reply = Reply::json(429, &serde_json::json!({ "retry_after_seconds": 90 })).after(90);
    write(&mut server, &reply, false).await.unwrap();
    drop(server);
    let mut got = String::new();
    client.read_to_string(&mut got).await.unwrap();
    let (head, _) = got.split_once("\r\n\r\n").unwrap();
    let headers: Vec<&str> = head.lines().collect();
    assert_eq!(headers[0], "HTTP/1.1 429 Too Many Requests");
    assert!(headers.contains(&"Retry-After: 90"), "{head}");
    // Only an answer that asks to wait says how long.
    let (mut server, mut client) = tokio::io::duplex(4096);
    write(&mut server, &Reply::error(400, "No."), false)
        .await
        .unwrap();
    drop(server);
    let mut got = String::new();
    client.read_to_string(&mut got).await.unwrap();
    assert!(!got.contains("Retry-After"), "{got}");
}

/// HEAD asks for the headers alone. A body after them would be read as
/// the start of the next answer by a client that keeps to that.
#[tokio::test]
async fn the_answer_to_a_head_request_is_its_headers_alone() {
    let (mut server, mut client) = tokio::io::duplex(4096);
    let reply = Reply::json(200, &serde_json::json!({ "ok": true }));
    write(&mut server, &reply, true).await.unwrap();
    drop(server);
    let mut got = String::new();
    client.read_to_string(&mut got).await.unwrap();
    let (head, body) = got.split_once("\r\n\r\n").unwrap();
    assert_eq!(body, "");
    assert!(head.contains("Content-Length: 12"), "as for a GET: {head}");
}

#[test]
fn an_error_is_a_sentence_in_json() {
    let reply = Reply::error(404, "No such thing.");
    assert_eq!(said(&reply), (404, "No such thing.".to_string()));
    assert_eq!(reply.content_type, "application/json");
}
