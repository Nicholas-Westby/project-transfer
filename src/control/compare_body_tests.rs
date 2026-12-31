use super::*;

fn read(body: &str) -> Result<CompareBody, String> {
    CompareBody::read(body.as_bytes()).map_err(|r| {
        let said: Value = serde_json::from_slice(&r.body).unwrap();
        assert_eq!(r.status, 400);
        said["error"].as_str().unwrap().to_string()
    })
}

#[test]
fn a_compare_names_its_project_and_may_name_the_computer_and_time() {
    let ask = read(r#"{"project": "garden"}"#).unwrap();
    assert_eq!(ask.project, "garden");
    assert_eq!((ask.computer, ask.timeout.as_secs()), (None, 120));
    let ask = read(r#"{"project": "garden", "computer": " ", "timeout_seconds": 30}"#).unwrap();
    assert_eq!((ask.computer, ask.timeout.as_secs()), (None, 30));
    let ask = read(r#"{"project": "garden", "computer": "Desk"}"#).unwrap();
    assert_eq!(ask.computer.as_deref(), Some("Desk"));
}

#[test]
fn what_isnt_a_compare_is_refused_and_said() {
    for (body, said) in [
        ("[]", "The body isn't JSON with the compare in an object."),
        (r#"{"project": " "}"#, "Say which project, by name or id."),
        (
            r#"{}"#,
            "The body isn't what a compare takes: missing field `project`.",
        ),
        (
            r#"{"project": "a", "timeout_seconds": 0}"#,
            "\"timeout_seconds\"",
        ),
    ] {
        let why = read(body).unwrap_err();
        assert!(why.contains(said), "{body}: {why}");
        assert!(why.ends_with("?topic=transfer shows a compare."), "{why}");
    }
    // A transfer's direction is no part of a compare, and is said.
    let why = read(r#"{"project": "a", "direction": "pull"}"#).unwrap_err();
    assert!(why.contains("unknown field `direction`"), "{why}");
}
