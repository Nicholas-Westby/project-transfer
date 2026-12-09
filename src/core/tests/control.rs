//! Where the control API answers and when. What it answers is in
//! `tests/control_api.rs`.

use super::*;
use std::net::TcpStream;

fn started(dir: &Path, control: ControlPort) -> AppCore {
    let o = StartOptions {
        control,
        ..opts(dir)
    };
    AppCore::start_with(store_in(dir), None, o).unwrap()
}

/// The address and the token once the API is up.
fn up(core: &AppCore) -> (SocketAddr, String) {
    wait_until(core, "the control API to start", |s| {
        matches!(s.control, ControlState::On { .. })
    });
    let ControlState::On { url, file } = core.state().control.clone() else {
        unreachable!()
    };
    let shown: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(shown["url"], url.as_str());
    let at = url.strip_prefix("http://").unwrap().parse().unwrap();
    (at, shown["token"].as_str().unwrap().to_string())
}

#[test]
fn it_answers_this_computer_alone_on_the_port_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    // A port that was free a moment ago.
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let core = started(dir.path(), ControlPort::At(port));
    let (at, _) = up(&core);
    assert_eq!(at, SocketAddr::from((Ipv4Addr::LOCALHOST, port)));
    assert!(TcpStream::connect(at).is_ok());
}

#[test]
fn a_taken_port_moves_it_and_says_where_to() {
    let dir = tempfile::tempdir().unwrap();
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    let core = started(dir.path(), ControlPort::At(port));
    let (at, _) = up(&core);
    assert_ne!(at.port(), port);
    assert!(at.ip().is_loopback());
    let said = core.state().activity.clone();
    let line = format!("Port {port} was in use, so the control API answers at http://{at}.");
    assert!(said.iter().any(|l| l.text.starts_with(&line)), "{said:#?}");
}

#[test]
fn turning_it_off_closes_it_and_takes_its_token_away() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("home/control-api.json");
    let core = started(dir.path(), ControlPort::At(0));
    let (at, token) = up(&core);
    core.act(Action::SetControlApi(false));
    core.settle();
    assert_eq!(core.state().control, ControlState::Off);
    assert!(TcpStream::connect(at).is_err(), "it still listens");
    assert!(!file.exists(), "programs still find an address and a token");
    assert_eq!(
        core.state().activity.last().unwrap().text,
        "Turned the control API off. Other programs can no longer use it."
    );
    // The choice is kept, so it stays off when the app starts again.
    drop(core);
    let core = started(dir.path(), ControlPort::At(0));
    core.settle();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(core.state().control, ControlState::Off);
    assert!(!file.exists());

    core.act(Action::SetControlApi(true));
    let (_, again) = up(&core);
    assert_ne!(
        again, token,
        "a token read before it was off still opens it"
    );
}

/// Closed, nothing of this app answers at the address in the file, and
/// whatever else listens there must not be sent the token.
#[test]
fn closing_the_app_takes_the_token_away_and_the_next_start_makes_another() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("home/control-api.json");
    let core = started(dir.path(), ControlPort::At(0));
    let (_, token) = up(&core);
    drop(core);
    assert!(!file.exists(), "the file outlived the app");
    // A copy that didn't get to tidy up leaves a file the next one replaces.
    std::fs::write(
        &file,
        format!(r#"{{"url":"http://127.0.0.1:1","token":"{token}"}}"#),
    )
    .unwrap();
    let core = started(dir.path(), ControlPort::At(0));
    let (_, next) = up(&core);
    assert_ne!(next, token);
}

#[test]
fn a_copy_started_without_it_never_listens() {
    let dir = tempfile::tempdir().unwrap();
    let core = started(dir.path(), ControlPort::Never);
    core.act(Action::SetControlApi(true));
    core.settle();
    assert_eq!(core.state().control, ControlState::Off);
    assert!(!dir.path().join("home/control-api.json").exists());
}
