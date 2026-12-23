use super::super::control_pull_words::tests::job;
use super::*;
use crate::control::ends::End;
use crate::control::pull::Gone;
use crate::transfer::Summary;
use serde_json::{Value, json};

const TIME: Duration = Duration::from_secs(90);

fn plan() -> Planned {
    Planned {
        folders: vec![("garden".into(), "/home/sam/Dev/garden".into())],
        removes: vec![Gone {
            folder: "garden".into(),
            rel: "old.txt".into(),
            line: "old.txt".into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn answered(went: Option<Went>, plan: Option<Planned>, out_of_time: bool) -> (u16, Value) {
    let waited = Waited {
        went,
        plan,
        out_of_time,
    };
    let me = End {
        id: uuid::Uuid::from_u128(1),
        name: "Here".into(),
    };
    let reply = reply(&job(), &me, waited, TIME, Duration::from_millis(1500));
    (reply.status, serde_json::from_slice(&reply.body).unwrap())
}

/// The pull's task ended without saying how, as a fault in it would end
/// it. Only what it had set out to take tells what it may have taken.
#[test]
fn a_pull_that_ended_without_a_word_while_writing_is_answered_as_one_that_stopped() {
    let (status, a) = answered(None, Some(plan()), false);
    assert_eq!(status, 200);
    assert_eq!(
        (&a["exit_code"], &a["timed_out"]),
        (&Value::Null, &json!(false))
    );
    assert_eq!(
        a["error"],
        "The pull stopped unexpectedly on this computer; the log says more (Settings, Open log \
         folder). What it copied, replaced or removed by then stays that way, and each file is \
         whole. Ask again to pull the rest."
    );
    assert_eq!(
        a["stdout"],
        "Folder `garden` is at /home/sam/Dev/garden\n\
         It had set out to remove these from this computer, as Host doesn't have them, and may \
         have removed some:\n  \
         garden/old.txt\n"
    );
    // Told to stop when the program's time ran out, and silent since:
    // the same answer, but for why.
    let (status, timed) = answered(None, Some(plan()), true);
    assert_eq!((status, &timed["timed_out"]), (200, &json!(true)));
    assert_eq!(timed["stdout"], a["stdout"]);
    assert_eq!(timed["exit_code"], Value::Null);
}

/// It tells its plan before it writes.
#[test]
fn a_pull_that_ended_without_a_word_before_writing_copied_nothing() {
    let (status, a) = answered(None, None, false);
    assert_eq!(status, 502);
    assert_eq!(
        a["error"],
        "The pull stopped unexpectedly on this computer before anything was copied. Ask again; \
         if it keeps happening, look at the log (Settings, Open log folder)."
    );
    let (status, a) = answered(None, None, true);
    assert_eq!(status, 504);
    let why = a["error"].as_str().unwrap();
    assert!(why.contains("so nothing was pulled"), "{why}");
}

/// What the pull said of itself is the answer, whatever the wait saw.
#[test]
fn a_pull_that_said_how_it_went_is_answered_with_that() {
    let went = Went::Ended(plan().into(), PullEnd::Done(Summary::default()));
    let (status, a) = answered(Some(went), None, true);
    assert_eq!((status, &a["exit_code"]), (200, &json!(0)));
    let cancelled = |by| Went::Unstarted(Cancelled.into(), by);
    assert_eq!(answered(Some(cancelled(By::Time)), None, true).0, 504);
    assert_eq!(answered(Some(cancelled(By::Window)), None, false).0, 409);
    let refused = crate::net::on_peer("Host doesn't let this computer pull from it.");
    let (status, a) = answered(Some(Went::Unstarted(refused, By::Window)), None, false);
    assert_eq!(status, 502);
    assert_eq!(
        a["error"],
        "Host doesn't let this computer pull from it. This happened on Host."
    );
}

/// Another computer began pushing the project here as the pull was about
/// to write: nothing was copied, and asking again later helps.
#[test]
fn a_pull_turned_away_by_a_push_coming_in_is_a_conflict() {
    let why = "Desk is pushing `garden` to this computer right now, so nothing was pulled. \
               Pull again once that is done.";
    let busy = crate::net::Busy(why.into());
    let (status, a) = answered(
        Some(Went::Unstarted(busy.into(), By::Window)),
        Some(plan()),
        false,
    );
    assert_eq!((status, &a["error"]), (409, &json!(why)), "{a}");
}
