//! What the help says of Pull files, held to what the API lists for one.

use super::tests::{ends, keys, offer, text};
use crate::control::commands::listed;
use crate::control::ends::with_ends;
use crate::control::pull::{Here, Theirs, with_places};
use crate::model::Direction;
use crate::protocol::{RemoteFolder, RemoteProject};
use crate::remote_commands::PULL_FILES;
use serde_json::Value;
use std::path::Path;

/// The entry of a project that has no place on this computer, and what it
/// has instead of its folders when the other computer says nothing of it.
#[test]
fn an_entry_says_where_a_pull_writes_by_the_names_the_text_gives() {
    let cmd = offer("Pull files", "", Some(PULL_FILES));
    let (me, there) = ends();
    let app = uuid::Uuid::from_u128(1);
    let info = RemoteProject {
        name: "garden-planner".into(),
        folders: vec![RemoteFolder {
            id: app,
            name: "app".into(),
            path: Some("/Users/sam/garden-planner/app".into()),
            home_hint: None,
            shown: None,
        }],
        primary: app,
        description: Default::default(),
        last_with_you: false,
    };
    let entry = |said: Result<(), String>| {
        let here = Here {
            projects: &[],
            projects_folder: Path::new("/home/me/Dev"),
        };
        let theirs = said.map(|()| Theirs {
            projects: &[],
            info: &info,
        });
        let entry = with_places(listed(&cmd), &cmd, &here, theirs);
        with_ends(entry, Direction::Pull, &me, &there)
    };
    let (known, unknown) = (entry(Ok(())), entry(Err("It didn't say.".into())));
    assert_eq!(known["folders"][0]["new"], true, "{known}");
    let unlike = |a: &Value, b: &Value| -> Vec<String> {
        let (a, b) = (keys(a), keys(b));
        a.into_iter().filter(|k| !b.contains(k)).collect()
    };
    assert_eq!(unlike(&unknown, &known), ["folders_unknown"]);
    assert_eq!(unlike(&known, &unknown), ["folders"]);
    let text = text();
    let line = text.lines().find(|l| l.starts_with("- `Pull files`"));
    let line = line.expect("the text has a line on Pull files");
    for name in ["`from`", "`to`", "`folders`", "`new`", "`folders_unknown`"] {
        assert!(line.contains(name), "{name}");
    }
    assert!(known["from"] == there.name.as_str() && known["to"] == me.name.as_str());
}
