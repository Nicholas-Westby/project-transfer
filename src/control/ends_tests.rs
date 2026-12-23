use super::*;

#[test]
fn a_pull_comes_here_and_a_push_goes_there() {
    let end = |id, name: &str| End {
        id: uuid::Uuid::from_u128(id),
        name: name.into(),
    };
    let (here, there) = (end(1, "Studio"), end(2, "Desk"));
    let said = |direction| with_ends(json!({ "name": "x" }), direction, &here, &there);
    assert_eq!(
        said(Direction::Pull),
        json!({
            "name": "x",
            "from": "Desk", "from_id": there.id,
            "to": "Studio", "to_id": here.id,
        })
    );
    assert_eq!(
        said(Direction::Push),
        json!({
            "name": "x",
            "from": "Studio", "from_id": here.id,
            "to": "Desk", "to_id": there.id,
        })
    );
}
