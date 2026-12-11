use super::*;
use crate::model::{CommandId, InstanceId, ProjectId};

fn job(direction: Direction) -> Job {
    Job {
        direction,
        computer: InstanceId::new_v4(),
        computer_name: "Desktop Swift Heron".into(),
        project: ProjectId::new_v4(),
        project_name: "garden".into(),
        command: None,
    }
}

#[test]
fn a_pull_and_a_push_name_the_two_computers_the_other_way_round() {
    let pull = job(Direction::Pull);
    assert_eq!(
        (pull.verb(), pull.done(), pull.to(), pull.from()),
        ("pull", "pulled", "this computer", "Desktop Swift Heron")
    );
    assert_eq!(pull.with(), "from Desktop Swift Heron");
    let push = job(Direction::Push);
    assert_eq!(
        (push.verb(), push.done(), push.to(), push.from()),
        ("push", "pushed", "Desktop Swift Heron", "this computer")
    );
    assert_eq!(push.with(), "to Desktop Swift Heron");
    assert_eq!(
        push.asked(),
        "A program on this computer asked to push `garden` to Desktop Swift Heron"
    );
}

#[test]
fn an_error_names_the_built_in_command_a_pull_ran_as_or_else_the_transfer() {
    let mut pull = job(Direction::Pull);
    assert_eq!(pull.named(), "The pull");
    pull.command = Some(RanAs {
        id: CommandId::new_v4(),
        label: "Pull files".into(),
        builtin: Some("pull_files".into()),
    });
    assert_eq!(pull.named(), "`Pull files`");
    assert_eq!(job(Direction::Push).named(), "The push");
}
