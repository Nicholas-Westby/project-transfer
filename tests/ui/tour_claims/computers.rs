//! The proofs of what is said of finding, pairing and letting in computers.

use super::cores::{Other, both, may_transfer, read, tree, write};
use super::desk::Desk;
use crate::core_support::{start, wait};
use project_transfer::address::this_computer;
use project_transfer::core::{Action, PairState};
use project_transfer::model::Direction;

/// This computer with its sheet of computers open, and one called Shed that
/// it doesn't know yet.
fn strangers() -> (Desk, Other) {
    let mut d = Desk::alone();
    let dir = tempfile::tempdir().unwrap();
    let there = Other {
        core: start(dir.path()),
        dir,
    };
    there.core.act(Action::Rename("Shed".into()));
    there.core.settle();
    d.press("Pair a computer");
    d.press("Pair another computer…");
    (d, there)
}

const PAIR: &str = "Pair Shed";

/// The network tells of Shed. In a test its address does: that computers
/// hear each other needs multicast, as `discovery`'s own tests do.
fn turns_up(d: &mut Desk, there: &Other) {
    let at = format!("127.0.0.1:{}", there.core.port());
    d.core.act(Action::AddByAddress(at));
    d.until("the other computer", |d| d.on(|n| n == PAIR).is_some());
}

pub fn found_computers_show() {
    let (mut d, there) = strangers();
    assert!(!d.says("Shed"), "{}", d.all());
    // It shows by itself in the sheet that is open.
    turns_up(&mut d, &there);
    let [name, pair] = ["Shed", PAIR].map(|n| d.place(n));
    assert!((name.center().y - pair.center().y).abs() < 12.0, "one row");
    assert!(name.top() > d.place("On this network").bottom() - 1.0);
}

pub fn pair_starts() {
    let (mut d, there) = strangers();
    turns_up(&mut d, &there);
    d.press(PAIR);
    d.press("Pair");
    wait(&there.core, "the question there", |s| {
        s.pair_prompt.is_some()
    });
    d.until("the code", |d| {
        let s = d.state();
        s.pairing
            .as_ref()
            .is_some_and(|p| p.state == PairState::Confirm)
    });
    let me = d.state().me.name.clone();
    let mut there = there.window();
    assert!(there.says(&me), "{}", there.all());
    // Its user's yes and this one's make them a pair.
    there.press("Pair");
    d.until("the answer", |d| d.on(|n| n == "Codes match").is_some());
    d.press("Codes match");
    let id = there.id();
    d.until("the pair", |d| d.state().peer(id).is_some());
}

pub fn address_reaches() {
    let (mut d, there) = strangers();
    let at = format!("127.0.0.1:{}", there.core.port());
    d.enter("Address of the other computer", &at);
    d.press("Add computer");
    d.until("the other computer", |d| d.on(|n| n == PAIR).is_some());
    d.press(PAIR);
    d.press("Pair");
    wait(&there.core, "the question there", |s| {
        s.pair_prompt.is_some()
    });
}

pub fn settings_show_the_address() {
    let (d, there) = strangers();
    // Also where the tests run in a container: a copy there has no address
    // that others could dial, and Settings says that in its place.
    there.core.state().in_container = false;
    let mut there = there.window();
    there.press("Settings");
    let (port, ipv6) = (there.core.port(), there.state().ipv6);
    let shown = there.under("Address");
    assert!(shown.contains(&port.to_string()), "{shown}");
    // Each address that the others could dial, with the port it answers at.
    for address in this_computer(port, ipv6) {
        assert!(shown.contains(&address), "{address} is not in {shown}");
    }
    let id = there.id();
    d.core
        .act(Action::AddByAddress(format!("127.0.0.1:{port}")));
    wait(&d.core, "it to answer there", |s| {
        s.discovered.iter().any(|f| f.id == id)
    });
}

const PUSH: &str = "Can push to this computer (replaces or deletes files here), Shed";
const PULL: &str = "Can pull from this computer (reads files here), Shed";

pub fn boxes_let_push_and_pull() {
    let (mut d, there, garden) = both(&[("beds.txt", "roses")]);
    let me = d.id();
    there.core.act(Action::SelectPeer(me));
    d.press_like("Shed, choose a computer");
    d.press("Manage paired computers…");
    // Each box alone, unticked and ticked again.
    for (name, lets) in [(PUSH, Direction::Push), (PULL, Direction::Pull)] {
        assert!(d.ticked(name));
        d.press(name);
        d.press("Take back permission");
        assert!(!d.ticked(name));
        for way in [Direction::Push, Direction::Pull] {
            let before = tree(&d.dir, "src/Garden");
            write(&there.dir, "Dev/Garden/note.txt", &format!("{name}{way:?}"));
            let went = may_transfer(&there.core, me, garden, way);
            assert_eq!(went, way != lets, "{way:?} without {name}");
            let same = tree(&d.dir, "src/Garden") == before;
            assert_eq!(same, !went || way == Direction::Pull);
        }
        d.press(name);
        assert!(d.ticked(name));
        write(
            &there.dir,
            "Dev/Garden/note.txt",
            &format!("{name} is back"),
        );
        assert!(may_transfer(&there.core, me, garden, lets), "{lets:?}");
    }
}

pub fn push_replaces_and_deletes() {
    let (d, there, garden) = both(&[("beds.txt", "roses"), ("shed.txt", "a rake")]);
    let me = d.id();
    there.core.act(Action::SelectPeer(me));
    write(&there.dir, "Dev/Garden/beds.txt", "tulips");
    std::fs::remove_file(there.dir.path().join("Dev/Garden/shed.txt")).unwrap();
    assert!(may_transfer(&there.core, me, garden, Direction::Push));
    let now = |file| read(&d.dir, &format!("src/Garden/{file}"));
    assert_eq!(now("beds.txt").as_deref(), Some("tulips"));
    assert_eq!(now("shed.txt"), None);
}

pub fn pull_only_reads() {
    let (d, there, garden) = both(&[("beds.txt", "roses"), ("shed.txt", "a rake")]);
    let me = d.id();
    there.core.act(Action::SelectPeer(me));
    // What would be replaced, added and removed were it a push.
    write(&d.dir, "src/Garden/beds.txt", "roses and tulips");
    write(&d.dir, "src/Garden/plan.txt", "a pond");
    std::fs::remove_file(d.path().join("src/Garden/shed.txt")).unwrap();
    write(&there.dir, "Dev/Garden/theirs.txt", "a fence");
    let before = tree(&d.dir, "src/Garden");
    assert!(may_transfer(&there.core, me, garden, Direction::Pull));
    assert_eq!(tree(&d.dir, "src/Garden"), before);
    // It did read them.
    let came = tree(&there.dir, "Dev/Garden");
    assert!(
        before
            .iter()
            .all(|(file, text)| came.get(file) == Some(text))
    );
}
