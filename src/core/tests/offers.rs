//! Asking paired computers what they run for this one.

use super::paired::*;
use super::*;

const LEFT_ALONE: &str = "It didn't answer a moment ago, so it wasn't asked again.";

use crate::control::commands::ASK_WAIT;
use crate::core::remote_offers::{Asked, Asking};
use crate::core::remote_offers_pulls::{SaysOfProjects, pulls_go_by};
use crate::model::ProjectId;
use crate::protocol::{RemoteProject, Response};
use std::collections::HashMap;

fn ask(f: &Fixture, asking: Asking) -> Asked {
    let core = f.core.core.clone();
    let runtime = f.core.runtime.as_ref().unwrap();
    runtime.block_on(async move { core.ask_around(asking).await })
}

/// Who didn't answer, each with why.
fn silent(f: &Fixture, quickly: bool) -> Vec<(InstanceId, String)> {
    let asking = if quickly { Asking::Run } else { Asking::List };
    let asked = ask(f, asking);
    asked.silent.into_iter().map(|s| (s.id, s.reason)).collect()
}

/// A run by name asks every computer first. One that is switched off
/// would hold each such run up for as long as it is given to answer.
#[test]
fn a_computer_that_did_not_answer_is_left_alone_by_the_runs_that_follow() {
    let [me, laptop, desktop] = [(); 3].map(|_| Fixture::new());
    pair(&me, &laptop, Some(closed_port()), None);
    for (on, other) in [(&me, &desktop), (&desktop, &me)] {
        pair(on, other, Some(at(other)), None);
    }
    let first = silent(&me, true);
    assert_eq!(first.len(), 1, "the desktop answers");
    assert_eq!(first[0].0, id(&laptop));
    assert_ne!(first[0].1, LEFT_ALONE, "it was asked this once");

    assert_eq!(silent(&me, true), [(id(&laptop), LEFT_ALONE.to_string())]);
    // The list is of what there is now, so it asks every time.
    let listing = silent(&me, false);
    assert_eq!(listing.len(), 1);
    assert_ne!(listing[0].1, LEFT_ALONE);
}

/// Anything it answers shows it is back, a poll or a run included.
#[test]
fn a_computer_that_answers_again_is_asked_like_any_other() {
    let [me, laptop] = [(); 2].map(|_| Fixture::new());
    pair(&me, &laptop, Some(closed_port()), None);
    assert_eq!(silent(&me, true).len(), 1);
    for (on, other) in [(&me, &laptop), (&laptop, &me)] {
        pair(on, other, Some(at(other)), None);
    }
    me.core.core.offers(id(&laptop), Some(vec![]));
    assert_eq!(silent(&me, true), [], "it was left alone still");
}

/// One that stays off is asked once in a while, not every time from then on.
#[test]
fn a_computer_still_silent_when_asked_again_is_left_alone_anew() {
    let silences = crate::core::remote_offers::Silences::default();
    let laptop = uuid::Uuid::from_u128(1);
    let start = Instant::now();
    let after = |seconds| start + Duration::from_secs(seconds);
    assert!(!silences.left_alone(laptop, start));
    silences.note(laptop, start);
    assert!(silences.left_alone(laptop, after(59)));
    assert!(!silences.left_alone(laptop, after(61)), "never asked again");
    silences.note(laptop, after(61));
    assert!(silences.left_alone(laptop, after(100)), "asked every time");
    silences.answered(laptop);
    assert!(!silences.left_alone(laptop, after(100)));
}

/// The list says where a pull would write, which takes what the other
/// computer says of the project just then. A run names no place, and
/// asks for none of it.
#[test]
fn the_list_asks_what_a_pull_goes_by_and_a_run_does_not() {
    let [me, host] = [(); 2].map(|_| Fixture::new());
    for (on, other) in [(&me, &host), (&host, &me)] {
        pair(on, other, Some(at(other)), None);
    }
    let project = host.create("garden", "beds").id;
    host.act(Action::LetPullFiles(project, vec![id(&me)]));

    let listing = ask(&me, Asking::List);
    assert!(listing.silent.is_empty());
    let offers = me.core.core.known_offers();
    let [cmd] = offers.as_slice() else {
        panic!("one command, Pull files: {}", offers.len());
    };
    let theirs = listing.pull_goes_by(cmd).unwrap();
    let folders: Vec<&str> = theirs
        .info
        .folders
        .iter()
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(
        (theirs.info.name.as_str(), folders),
        ("garden", vec!["beds"])
    );
    let listed: Vec<_> = theirs.projects.iter().map(|p| p.id).collect();
    assert_eq!(listed, [project]);

    let running = ask(&me, Asking::Run);
    assert!(running.silent.is_empty());
    assert_eq!(
        running.pull_goes_by(cmd).err().unwrap(),
        format!(
            "{} wasn't asked about this project yet. Ask for the list again.",
            name(&host)
        )
    );
}

/// A computer that answers the `n`th question with what `then` gives
/// for it, and never answers one it gives nothing for.
struct Scripted<F>(Vec<ProjectId>, F);

impl<F: FnMut(usize) -> Option<anyhow::Result<Response>> + Send> SaysOfProjects for Scripted<F> {
    async fn of(&mut self, project: ProjectId) -> anyhow::Result<Response> {
        self.0.push(project);
        match (self.1)(self.0.len()) {
            Some(answer) => answer,
            None => std::future::pending().await,
        }
    }
}

/// The list asks a computer about each project it lets this one pull,
/// one after another. What it doesn't say in time, or once the connection
/// broke, is unknown for those projects alone: it costs nothing the
/// computer said before, and the computer is not one that didn't answer.
#[tokio::test(start_paused = true)]
async fn what_a_computer_does_not_say_of_a_project_is_unknown_for_that_project_alone() {
    let ids = [1u128, 2, 3].map(uuid::Uuid::from_u128);
    let info = || {
        Ok(Response::ProjectInfo(Some(RemoteProject {
            name: "garden".into(),
            folders: Vec::new(),
            primary: uuid::Uuid::from_u128(9),
            description: Default::default(),
            last_with_you: false,
        })))
    };
    type Said = HashMap<ProjectId, Result<RemoteProject, String>>;
    let first = |said: &Said| said[&ids[0]].clone().map(|p| p.name);
    let rest = |said: &Said| -> Vec<Option<String>> {
        ids[1..].iter().map(|id| said[id].clone().err()).collect()
    };

    // The connection breaks on the second: the third is not asked on it.
    let mut host = Scripted(Vec::new(), |n| match n {
        1 => Some(info()),
        _ => Some(Err(anyhow::anyhow!("broken pipe"))),
    });
    let (said, whole) = pulls_go_by("Host", ids.to_vec(), ASK_WAIT, &mut host).await;
    assert!(!whole);
    assert_eq!(host.0, ids[..2]);
    assert_eq!(first(&said), Ok("garden".to_string()));
    let lost = "The connection to Host broke before it said what a pull goes by. Ask for the \
                list again.";
    assert_eq!(
        rest(&said),
        [Some(lost.to_string()), Some(lost.to_string())]
    );

    // It never answers about the second: the time is for all of them.
    let mut host = Scripted(Vec::new(), |n| (n == 1).then(info));
    let (said, whole) = pulls_go_by("Host", ids.to_vec(), ASK_WAIT, &mut host).await;
    assert!(!whole);
    assert_eq!(host.0, ids[..2]);
    assert_eq!(first(&said), Ok("garden".to_string()));
    let late = "Host didn't say in time what a pull goes by. Ask for the list again.";
    assert_eq!(
        rest(&said),
        [Some(late.to_string()), Some(late.to_string())]
    );

    // All said: the connection is one to say goodbye on. A project it
    // offers twice is asked about once, and takes no time from the rest.
    let mut host = Scripted(Vec::new(), |_| Some(Ok(Response::ProjectInfo(None))));
    let twice = [ids[0], ids[1], ids[0], ids[2]].to_vec();
    let (said, whole) = pulls_go_by("Host", twice, ASK_WAIT, &mut host).await;
    assert!(whole);
    assert_eq!(host.0, ids);
    let gone = "Host no longer has the project. Ask for the list again.";
    assert_eq!(said[&ids[0]].clone().err().as_deref(), Some(gone));
}
