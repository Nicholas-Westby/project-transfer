use super::*;
use crate::control::proposal_body::ProposalBody;
use crate::control::proposal_find::find;
use serde_json::json;
use uuid::Uuid;

fn project(n: u128, name: &str) -> ProjectSummary {
    ProjectSummary {
        id: Uuid::from_u128(n),
        name: name.into(),
    }
}

/// `Release` for `garden`, the first of `projects` on the computer it goes
/// to: `Build` and, in a group, `Format` of the project `given`.
fn sent(given: &str, projects: &[ProjectSummary], options: bool) -> Result<ProposedItem, String> {
    let steps = json!([
        {"run": "Build"},
        {"group": "Tidy", "steps": [{"run": "Format", "project": given}]},
    ]);
    let id = projects[0].id;
    let body = json!({"items": [{"project": id, "name": "Release", "chain": steps}]});
    let body = ProposalBody::read(&serde_json::to_vec(&body).unwrap());
    let there = There {
        name: "Desktop",
        projects,
        offered: &[],
        both: Some(&[]),
        options,
        reasons: options,
        project_edits: options,
    };
    match find(&body.unwrap_or_else(|_| panic!("{given}")).items, &there) {
        Ok(mut found) => Ok(found.remove(0).0),
        Err(problems) => Err(problems[0].problem.clone()),
    }
}

/// The project that the second step of what goes out says it is of.
fn says(sent: Result<ProposedItem, String>) -> Option<String> {
    let mut item = sent.unwrap();
    let steps = steps_of(&mut item.what).unwrap().numbered();
    assert_eq!(steps[0].1.command, "Build".into());
    steps[1].1.command.project.clone()
}

/// So that a version that knows no step of another project takes it too.
#[test]
fn a_step_that_names_the_chains_own_project_goes_out_without_one() {
    let all = [project(10, "garden"), project(11, "tools")];
    let id = Uuid::from_u128(10).to_string();
    for given in ["garden", " Garden ", &id] {
        assert_eq!(says(sent(given, &all, false)), None, "{given}");
    }
    assert_eq!(says(sent("tools", &all, true)), Some("tools".into()));
    // Which of the two is meant is for that computer to ask.
    let twins = [project(10, "garden"), project(11, "Garden")];
    assert_eq!(says(sent("garden", &twins, true)), Some("garden".into()));
    assert_eq!(says(sent(&id, &twins, true)), None);
}

/// It would read past the project and run a command of the chain's own.
#[test]
fn an_older_version_is_sent_no_step_of_another_project() {
    let all = [project(10, "garden"), project(11, "tools")];
    // Nor one that isn't there, which only that computer could say.
    for given in ["tools", "nothing"] {
        assert_eq!(
            sent(given, &all, false).unwrap_err(),
            "The version of Project Transfer on Desktop takes no step of another project in a \
             chain. Ask its user to update it, or leave that out."
        );
    }
}

/// Only signs of those go along, and of no other project here.
#[test]
fn the_projects_that_steps_name_are_told_by_name_or_id() {
    let all = [project(10, "garden"), project(11, "tools")];
    let named = |given: &str, n: u128| {
        let item = sent(given, &all, true).unwrap();
        names_project(&item, &all, Uuid::from_u128(n))
    };
    let id = Uuid::from_u128(11).to_string();
    assert!(named("Tools", 11) && named(&id, 11));
    assert!(!named("tools", 10) && !named("tools", 12) && !named("other", 11));
}
