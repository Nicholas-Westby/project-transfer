use super::*;
use crate::control::commands::Offered;
use crate::model::Os;
use crate::net::Place;
use crate::protocol::RemoteCommand;
use crate::transfer::{Failure, LeftOut};

pub(in crate::core) fn cmd() -> Offered {
    Offered {
        computer: uuid::Uuid::from_u128(7),
        computer_name: "Host".into(),
        command: RemoteCommand {
            gated: false,
            id: uuid::Uuid::from_u128(1),
            label: "Pull files".into(),
            line: String::new(),
            description: String::new(),
            input_types: Vec::new(),
            project: uuid::Uuid::from_u128(2),
            project_name: "Garden".into(),
            os: Os::current(),
            builtin: Some("pull_files".into()),
            app: None,
            chain: None,
        },
    }
}

const TIME: Duration = Duration::from_secs(90);

/// The pull `cmd` runs as.
pub(in crate::core) fn job() -> Job {
    Job::of_builtin(&cmd())
}

pub(super) fn failed(rel: &str) -> Failure {
    Failure {
        folder: "garden".into(),
        rel: rel.into(),
        why: "Permission denied".into(),
        place: Place::Here,
        part_gone: false,
    }
}

pub(super) fn said(went: Went) -> (bool, String) {
    told(&job(), &went, TIME)
}

fn done(s: Summary) -> Went {
    Went::Ended(Default::default(), PullEnd::Done(s))
}

#[test]
fn a_pull_with_no_file_to_bring_says_what_it_did_instead() {
    let none = Summary::default();
    assert_eq!(
        said(done(none.clone())),
        (
            false,
            "A program on this computer asked to pull `Garden` from Host: nothing to pull."
                .to_string()
        )
    );
    let told = |plan: Planned| said(Went::Ended(plan.into(), PullEnd::Done(none.clone())));
    // The check goes on showing these as changes.
    let name = vec![("app/README.md".to_string(), "why".to_string())];
    let skipped = Planned {
        skipped: name.clone(),
        ..Default::default()
    };
    let stays = Planned {
        left_in_place: name,
        ..Default::default()
    };
    for plan in [skipped, stays] {
        assert_eq!(
            told(plan).1,
            "A program on this computer asked to pull `Garden` from Host: nothing to pull, \
             apart from what is skipped."
        );
    }
    let description = Planned {
        description: true,
        ..Default::default()
    };
    assert_eq!(
        told(description),
        (
            false,
            "A program on this computer asked to pull `Garden` from Host: the files matched \
             already, and `Garden` has the description from Host now."
                .to_string()
        )
    );
    let folders = Planned {
        differs: true,
        ..Default::default()
    };
    assert_eq!(
        told(folders).1,
        "A program on this computer asked to pull `Garden` from Host: only empty folders were \
         missing, and are made now."
    );
    // "Nothing to pull" would be wrong of a project the pull just made.
    let new = Planned {
        new_project: true,
        ..Default::default()
    };
    assert_eq!(
        told(new.clone()),
        (
            false,
            "A program on this computer asked to pull `Garden` from Host: there were no files \
             to pull. The project is new on this computer."
                .to_string()
        )
    );
    let made = Planned {
        differs: true,
        ..new
    };
    assert_eq!(
        told(made).1,
        "A program on this computer asked to pull `Garden` from Host: only empty folders were \
         missing, and are made now. The project is new on this computer."
    );
}

#[test]
fn files_that_failed_and_folders_left_out_are_said() {
    let s = Summary {
        files: 1,
        took_ms: 100,
        failures: vec![failed("a")],
        ..Default::default()
    };
    let (warning, text) = said(done(s));
    assert!(warning);
    // A removal that failed is one of them, so "copied" alone would be wrong.
    assert!(
        text.ends_with(
            " 1 could not be copied or removed; open the log folder in Settings to see why."
        ),
        "{text}"
    );
    let plan = Planned {
        left_out: vec![LeftOut {
            name: "docs".into(),
            reason: "It is not on Host, and pulling it would empty the copy here.".into(),
        }],
        ..Default::default()
    };
    let (_, text) = said(Went::Ended(plan.into(), PullEnd::Done(Summary::default())));
    assert_eq!(
        text,
        "A program on this computer asked to pull `Garden` from Host: nothing was pulled. Left \
         out folder `docs`: It is not on Host, and pulling it would empty the copy here."
    );
}

/// The project is taken in before the first file, so it is on this
/// computer also when none of its files came.
#[test]
fn a_first_pull_that_brought_nothing_still_says_the_project_is_new() {
    let plan = Planned {
        new_project: true,
        ..Default::default()
    };
    let s = Summary {
        failures: vec![failed("a")],
        ..Default::default()
    };
    let (warning, text) = said(Went::Ended(plan.into(), PullEnd::Done(s)));
    assert!(warning);
    assert_eq!(
        text,
        "A program on this computer asked to pull `Garden` from Host: nothing was pulled. The \
         project is new on this computer. 1 could not be copied or removed; open the log folder \
         in Settings to see why."
    );
}

#[test]
fn a_pull_that_never_wrote_says_what_stopped_it() {
    let cancelled = |by| said(Went::Unstarted(Cancelled.into(), by));
    assert_eq!(
        cancelled(By::Time),
        (
            true,
            "A program on this computer asked to pull `Garden` from Host, and its 90 seconds \
             ran out while the folders were compared. Nothing was pulled."
                .to_string()
        )
    );
    assert_eq!(
        cancelled(By::Leaving).1,
        "A program on this computer asked to pull `Garden` from Host, and stopped waiting \
         while the folders were compared. Nothing was pulled."
    );
    // Nothing was compared either where nobody there had approved it.
    let waited = || anyhow::Error::from(Cancelled).context(Unapproved);
    assert_eq!(
        said(Went::Unstarted(waited(), By::Time)).1,
        "A program on this computer asked to pull `Garden` from Host, and its 90 seconds ran \
         out before anyone there approved it. Nothing was pulled."
    );
    assert_eq!(
        said(Went::Unstarted(waited(), By::Leaving)).1,
        "A program on this computer asked to pull `Garden` from Host, and stopped waiting \
         before anyone there approved it. Nothing was pulled."
    );
    assert_eq!(
        cancelled(By::Window).1,
        "A program on this computer asked to pull `Garden` from Host, which was cancelled here \
         before anything was copied."
    );
    let refused = crate::net::on_peer("Host doesn't let this computer pull from it.");
    assert_eq!(
        said(Went::Unstarted(refused, By::Window)),
        (
            true,
            "A program on this computer asked to pull `Garden` from Host: Host doesn't let this \
             computer pull from it. This happened on Host."
                .to_string()
        )
    );
}

#[test]
fn a_pull_stopped_while_writing_says_what_it_did_stays() {
    let ended = |by: By| said(Went::Ended(Default::default(), by.end("pull")));
    assert_eq!(
        ended(By::Time),
        (
            true,
            "A program on this computer asked to pull `Garden` from Host, which was stopped \
             when its 90 seconds ran out. What it copied, replaced or removed by then stays \
             that way."
                .to_string()
        )
    );
    assert_eq!(
        ended(By::Window).1,
        "A program on this computer asked to pull `Garden` from Host, which stopped: The pull \
         was cancelled in the Project Transfer window on this computer. What it copied, \
         replaced or removed by then stays that way."
    );
}

/// A fault in the pull's task ends it without its last line. The window
/// still says that a pull ran, which may have removed things by then.
#[test]
fn a_pull_that_ended_without_a_word_is_said_in_the_window() {
    use crate::core::state::{ActivityKind, UiState};
    let me = serde_json::from_value(serde_json::json!({
        "id": uuid::Uuid::nil(),
        "name": "Desk",
        "projects_folder": "/",
    }))
    .unwrap();
    let ui = StateHandle::new(UiState::new(me, 0), None);
    let lines = |ui: &StateHandle| -> Vec<(ActivityKind, String)> {
        let s = ui.lock();
        s.activity
            .iter()
            .map(|l| (l.kind, l.text.clone()))
            .collect()
    };
    // It said how it went, which is all there is to say.
    Unsaid::of(&ui, &job()).said();
    assert_eq!(lines(&ui), []);

    let fault = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _unsaid = Unsaid::of(&ui, &job());
        panic!("a fault in the pull");
    }));
    assert!(fault.is_err());
    let said = "A program on this computer asked to pull `Garden` from Host, and the pull \
                stopped unexpectedly here. Whatever it copied, replaced or removed by then \
                stays that way; the log says more (Settings, Open log folder).";
    assert_eq!(lines(&ui), [(ActivityKind::Warn, said.to_string())]);
}

#[test]
fn the_first_reason_a_pull_was_stopped_for_stands() {
    let why = WhyStopped::default();
    assert_eq!(why.get(), By::Window);
    why.time_ran_out();
    why.program_left();
    assert_eq!(why.get(), By::Time);
}
