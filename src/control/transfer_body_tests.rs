use super::*;
use serde_json::json;

fn read(body: Value) -> Result<TransferBody, (u16, String)> {
    TransferBody::read(body.to_string().as_bytes()).map_err(|r| {
        let said: Value = serde_json::from_slice(&r.body).unwrap();
        (r.status, said["error"].as_str().unwrap().to_string())
    })
}

#[test]
fn a_transfer_names_its_direction_and_project_and_may_name_the_computer() {
    let pull = read(json!({ "direction": "pull", "project": "garden" })).unwrap();
    assert_eq!(
        pull,
        TransferBody {
            direction: Direction::Pull,
            project: "garden".into(),
            computer: None,
            timeout: Duration::from_secs(120),
            only: None,
            length: Length::default(),
        }
    );
    let short = read(json!({ "direction": "pull", "project": "garden", "brief": true })).unwrap();
    assert_eq!(short.length, Length::brief(true));
    let push = json!({
        "direction": "push",
        "project": "garden",
        "computer": "Desktop",
        "timeout_seconds": 600
    });
    let push = read(push).unwrap();
    assert_eq!(push.direction, Direction::Push);
    assert_eq!(push.computer.as_deref(), Some("Desktop"));
    assert_eq!(push.timeout, Duration::from_secs(600));
    let blank = json!({ "direction": "pull", "project": "garden", "computer": " " });
    assert_eq!(read(blank).unwrap().computer, None);
}

#[test]
fn what_isnt_a_transfer_is_refused_and_said() {
    let refused = |body: Value, part: &str| {
        let (status, why) = read(body).unwrap_err();
        assert_eq!(status, 400, "{why}");
        assert!(why.contains(part), "{why}");
        assert!(why.ends_with("?topic=transfer shows a transfer."), "{why}");
    };
    refused(
        json!({ "direction": "sync", "project": "garden" }),
        "\"push\" or \"pull\"",
    );
    refused(json!({ "project": "garden" }), "missing field `direction`");
    refused(json!({ "direction": "pull" }), "missing field `project`");
    refused(
        json!({ "direction": "pull", "project": "  " }),
        "Say which project",
    );
    refused(
        json!({ "direction": "pull", "project": "garden", "timeout_seconds": 0 }),
        "from 1 to 3600",
    );
    refused(
        json!({ "direction": "pull", "project": "garden", "send_everything": true }),
        "unknown field `send_everything`",
    );
    refused(json!(["pull"]), "in an object");
}
