//! The proofs of what is said of Push, Pull, Sync and what goes with them.

use super::cores::{Other, both, checks, read, tree, write};
use super::desk::Desk;
use project_transfer::core::TransferState;

/// The two ways a project's page has for a push and a pull: the plain
/// buttons, which open a preview, and once a check found what differs, a card
/// with those files, whose button starts at once.
const WAYS: [bool; 2] = [false, true];

/// Garden on both computers, with two files.
fn garden() -> (Desk, Other) {
    let (desk, there, _) = both(&[("beds.txt", "roses"), ("shed.txt", "a rake")]);
    (desk, there)
}

/// Opens the list of what a push or a pull would do: `verb` is the start of
/// its button.
fn list(d: &mut Desk, verb: &str, card: bool) {
    let plain = match verb {
        "Push" => "Push to Shed",
        _ => "Pull from Shed",
    };
    match card {
        true => d.core.act(checks(true, 15)),
        false => d.press(plain),
    }
    let starts = format!("{verb} ");
    d.until("the list", |d| {
        d.on(|n| n.starts_with(&starts) && n != plain).is_some()
    });
}

/// Starts it from there and waits for its end.
fn go(d: &mut Desk, verb: &str) {
    let starts = format!("{verb} 1 ");
    d.until("the button", |d| d.on(|n| n.starts_with(&starts)).is_some());
    d.press_like(&starts);
    over(d);
}

pub fn over(d: &mut Desk) {
    d.until("the transfer to end", |d| {
        let s = d.state();
        let failed = matches!(s.transfer, TransferState::Failed(_));
        assert!(!failed, "{:?}", s.transfer);
        let last = s
            .activity
            .last()
            .is_some_and(|l| l.text.starts_with("Pushed ") || l.text.starts_with("Pulled "));
        last && matches!(s.transfer, TransferState::Idle | TransferState::Finished(_))
    });
    if d.control(|n| n == "Done").is_some() {
        d.press("Done");
    }
}

pub fn push_sends() {
    for card in WAYS {
        let (mut d, there) = garden();
        write(&d.dir, "src/Garden/beds.txt", "roses and tulips");
        list(&mut d, "Push", card);
        go(&mut d, "Push");
        assert_eq!(tree(&there.dir, "Dev/Garden"), tree(&d.dir, "src/Garden"));
        let sent = read(&there.dir, "Dev/Garden/beds.txt");
        assert_eq!(sent.as_deref(), Some("roses and tulips"), "{card}");
    }
}

pub fn push_leaves_unticked() {
    for card in WAYS {
        let (mut d, there) = garden();
        write(&d.dir, "src/Garden/beds.txt", "roses and tulips");
        write(&d.dir, "src/Garden/shed.txt", "a rake and a spade");
        list(&mut d, "Push", card);
        d.press(if card {
            "beds.txt, changed"
        } else {
            "beds.txt"
        });
        go(&mut d, "Push");
        let there = tree(&there.dir, "Dev/Garden");
        assert_eq!(there["beds.txt"], "roses", "{card}");
        assert_eq!(there["shed.txt"], "a rake and a spade", "{card}");
    }
}

pub fn pull_brings() {
    for card in WAYS {
        let (mut d, there) = garden();
        write(&there.dir, "Dev/Garden/beds.txt", "roses and tulips");
        list(&mut d, "Pull", card);
        go(&mut d, "Pull");
        assert_eq!(tree(&d.dir, "src/Garden"), tree(&there.dir, "Dev/Garden"));
        let came = read(&d.dir, "src/Garden/beds.txt");
        assert_eq!(came.as_deref(), Some("roses and tulips"), "{card}");
    }
}

pub fn pull_lists_what_goes() {
    for card in WAYS {
        let (mut d, there) = garden();
        write(&there.dir, "Dev/Garden/beds.txt", "roses and tulips");
        std::fs::remove_file(there.dir.path().join("Dev/Garden/shed.txt")).unwrap();
        let before = tree(&d.dir, "src/Garden");
        list(&mut d, "Pull", card);
        let (replaced, deleted) = match card {
            true => ("beds.txt, changed", "shed.txt, removed"),
            false => ("beds.txt", "shed.txt"),
        };
        for name in [replaced, deleted] {
            assert!(d.ticked(name), "{name} is not in\n{}", d.all());
        }
        if !card {
            assert!(d.says("Removed here (1 file)"), "{}", d.all());
            assert!(d.says("Changed (1 file)"), "{}", d.all());
        }
        assert_eq!(tree(&d.dir, "src/Garden"), before);
        d.until("the button", |d| d.on(|n| n.starts_with("Pull ")).is_some());
        d.press_like(if card {
            "Pull 1 change, delete"
        } else {
            "Pull 2 "
        });
        over(&mut d);
        assert_eq!(tree(&d.dir, "src/Garden"), tree(&there.dir, "Dev/Garden"));
    }
}

/// Files changed on both computers, more of them on one, and Sync chosen.
/// Returns the start of its preview's button too.
fn sync(more_here: bool) -> (Desk, Other, &'static str) {
    let files = ["a", "b", "c"].map(|n| (n, "first"));
    let (mut d, there, _) = both(&files);
    let (one, two) = ((&d.dir, "src/Garden"), (&there.dir, "Dev/Garden"));
    let (most, least) = if more_here { (one, two) } else { (two, one) };
    for name in ["a", "b"] {
        write(
            most.0,
            &format!("{}/{name}", most.1),
            "changed where most did",
        );
    }
    write(least.0, &format!("{}/c", least.1), "changed where one did");
    d.press("Sync with Shed");
    let starts = if more_here { "Push 2 " } else { "Pull 2 " };
    d.until("the preview", |d| d.on(|n| n.starts_with(starts)).is_some());
    (d, there, starts)
}

pub fn sync_goes_one_way() {
    for more_here in [true, false] {
        let (mut d, there, starts) = sync(more_here);
        let before = [tree(&d.dir, "src/Garden"), tree(&there.dir, "Dev/Garden")];
        d.press_like(starts);
        over(&mut d);
        let after = [tree(&d.dir, "src/Garden"), tree(&there.dir, "Dev/Garden")];
        let (from, to) = if more_here { (0, 1) } else { (1, 0) };
        assert_eq!(after[from], before[from], "nothing went the other way");
        assert_eq!(after[to]["a"], before[from]["a"]);
        assert_eq!(after[to]["b"], before[from]["b"]);
    }
}

pub fn sync_says_which_way() {
    for more_here in [true, false] {
        let (d, there, _) = sync(more_here);
        let (title, why) = match more_here {
            true => ("Push Garden to Shed", "Sync chose to push:"),
            false => ("Pull Garden from Shed", "Sync chose to pull:"),
        };
        assert!(d.says(title) && d.says(why), "{}", d.all());
        // It said so before anything went either way.
        let [here, there] = [tree(&d.dir, "src/Garden"), tree(&there.dir, "Dev/Garden")];
        for file in ["a", "b", "c"] {
            assert_ne!(here[file], there[file], "{file}");
        }
    }
}

/// Garden with a file that the ignore list leaves out, made here after both
/// computers got the project.
fn with_ignored() -> (Desk, Other) {
    let (d, there) = garden();
    write(&d.dir, "src/Garden/node_modules/pump.js", "drip");
    write(&d.dir, "src/Garden/beds.txt", "roses and tulips");
    (d, there)
}

const IGNORED: &str = "Dev/Garden/node_modules/pump.js";

fn everything(d: &mut Desk) {
    d.press("Send everything");
    // It asks first: this can be a lot of files.
    d.press("Send everything");
    assert!(d.ticked("Send everything"));
    d.press("Push to Shed");
    d.until("the preview", |d| {
        d.on(|n| n.starts_with("Push 2 ")).is_some()
    });
    d.press_like("Push 2 ");
    over(d);
}

pub fn everything_sends_ignored() {
    let (mut d, there) = with_ignored();
    everything(&mut d);
    assert_eq!(read(&there.dir, IGNORED).as_deref(), Some("drip"));
}

pub fn everything_holds_once() {
    let (mut d, there) = with_ignored();
    everything(&mut d);
    assert!(!d.ticked("Send everything"), "it is still on");
    // And so the next transfer has the usual exclusions again.
    write(&d.dir, "src/Garden/node_modules/pump.js", "drip, drip");
    write(&d.dir, "src/Garden/beds.txt", "tulips");
    list(&mut d, "Push", false);
    go(&mut d, "Push");
    assert_eq!(read(&there.dir, IGNORED).as_deref(), Some("drip"));
}

pub fn ignored_stays_behind() {
    for card in WAYS {
        let (mut d, there) = with_ignored();
        list(&mut d, "Push", card);
        go(&mut d, "Push");
        assert_eq!(read(&there.dir, IGNORED), None);
        let sent = read(&there.dir, "Dev/Garden/beds.txt");
        assert_eq!(sent.as_deref(), Some("roses and tulips"));
    }
}
