use super::super::{Kept, Order, pass};
use super::Cannot;
use crate::model::{Direction, Folder, Project};
use crate::net::test_support::{answering, shared};
use crate::protocol::Request;
use serde_json::json;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

const GARDEN: Uuid = Uuid::from_u128(1);
const APP: Uuid = Uuid::from_u128(2);

/// Tries a pass with Studio, which has `garden`, allows everything and has a
/// version from before continuous pushes. Returns what it was asked, and why
/// it didn't go on: a scan is all it takes to see how it is asked.
async fn with_an_older_version(direction: Direction) -> (Vec<Request>, anyhow::Error) {
    let dir = tempfile::tempdir().unwrap();
    let (shared, _events) = shared(dir.path());
    shared.projects.write().await.push(Project {
        id: GARDEN,
        name: "garden".into(),
        primary: APP,
        folders: vec![Folder {
            id: APP,
            name: "app".into(),
            local_path: Some(dir.path().to_owned()),
        }],
        commands: Vec::new(),
        last_transfer: None,
        description: Default::default(),
    });
    let heard = Arc::new(Mutex::new(Vec::new()));
    let hears = heard.clone();
    let mut conn = answering(move |asked| {
        let answer = match &asked {
            Request::Status => json!({ "Status": {
                "allows": { "may_push_to_me": true, "may_pull_from_me": true },
                "projects": [{ "id": GARDEN, "name": "garden" }],
            }}),
            Request::ProjectInfo { .. } => json!({ "ProjectInfo": {
                "name": "garden",
                "folders": [{ "id": APP, "name": "app", "path": "D:\\garden" }],
                "primary": APP,
            }}),
            _ => json!({ "Refused": { "reason": "That is all." } }),
        };
        hears.lock().unwrap().push(asked);
        (answer, Vec::new())
    });
    let order = Order {
        id: Uuid::from_u128(3),
        peer: conn.peer_id(),
        project: GARDEN,
        direction,
        spare: Default::default(),
        told: false,
        began: false,
        reads: Default::default(),
    };
    let (progress, _) = tokio::sync::mpsc::unbounded_channel();
    let mut kept = Kept::default();
    let stop = Default::default();
    let tried = pass(
        &mut conn,
        &shared,
        &order,
        &mut kept,
        |_| {},
        progress,
        &stop,
    )
    .await;
    let heard = heard.lock().unwrap().clone();
    (heard, tried.unwrap_err())
}

/// Its passes are transfers like any other to it: what it doesn't know it
/// would answer with an error, or drop without a word.
#[tokio::test]
async fn an_older_version_is_pushed_to_without_a_word_it_does_not_know() {
    let (heard, _) = with_an_older_version(Direction::Push).await;
    let scan = heard.iter().find_map(|asked| match asked {
        Request::Manifest { pass, .. } => Some(*pass),
        _ => None,
    });
    assert_eq!(scan, Some(None), "{heard:#?}");
    let of_it = |asked: &Request| {
        matches!(
            asked,
            Request::Continuous { .. } | Request::EndContinuous { .. }
        )
    };
    assert!(!heard.iter().any(of_it), "{heard:#?}");
}

#[tokio::test]
async fn an_older_version_cannot_be_pulled_from_as_it_changes() {
    let (heard, why) = with_an_older_version(Direction::Pull).await;
    assert_eq!(heard, [Request::Status], "no more than that is asked");
    let Cannot(why) = why.downcast_ref().unwrap();
    assert!(
        why.starts_with("Update Project Transfer on Studio"),
        "{why}"
    );
}
