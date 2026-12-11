//! What a computer says, asked for the list of commands, of each project
//! whose files it lets this one pull: where a pull of it would write.

use crate::model::ProjectId;
use crate::protocol::{RemoteProject, Request, Response};
use std::collections::HashMap;
use std::time::Duration;

/// What is asked about one project at a time: the connection to a
/// computer. A trait, so that a test can stand in for one that stops
/// answering.
pub(super) trait SaysOfProjects: Send {
    fn of(&mut self, project: ProjectId) -> impl Future<Output = anyhow::Result<Response>> + Send;
}

impl SaysOfProjects for crate::net::Connection {
    async fn of(&mut self, project: ProjectId) -> anyhow::Result<Response> {
        self.request(&Request::ProjectInfo { project }).await
    }
}

/// What a computer says of each of `projects` when `ask` asks it, one
/// after another, with `wait` for all of them together, and whether it
/// said all of it. What it didn't say in time, or once the connection
/// broke, is told as unknown for those projects alone, each with why.
pub(super) async fn pulls_go_by(
    name: &str,
    projects: Vec<ProjectId>,
    wait: Duration,
    ask: &mut impl SaysOfProjects,
) -> (HashMap<ProjectId, Result<RemoteProject, String>>, bool) {
    let by = tokio::time::Instant::now() + wait;
    let mut infos = HashMap::new();
    // Why the rest can't be asked, once something stopped the asking.
    let mut stopped: Option<String> = None;
    for project in projects {
        // Offered twice, it is asked about once.
        if infos.contains_key(&project) {
            continue;
        }
        if let Some(why) = &stopped {
            infos.insert(project, Err(why.clone()));
            continue;
        }
        let said = match tokio::time::timeout_at(by, ask.of(project)).await {
            Ok(Ok(answer)) => of_project(name, answer),
            lost => {
                let why = match lost {
                    Ok(_) => format!(
                        "The connection to {name} broke before it said what a pull goes by. \
                         Ask for the list again."
                    ),
                    Err(_) => format!(
                        "{name} didn't say in time what a pull goes by. Ask for the list again."
                    ),
                };
                stopped = Some(why.clone());
                Err(why)
            }
        };
        infos.insert(project, said);
    }
    let whole = stopped.is_none();
    (infos, whole)
}

/// What `name` answered when asked about one project, or why that says
/// nothing of where a pull would write.
fn of_project(name: &str, answer: Response) -> Result<RemoteProject, String> {
    match answer {
        Response::ProjectInfo(Some(info)) => Ok(info),
        Response::ProjectInfo(None) => Err(format!(
            "{name} no longer has the project. Ask for the list again."
        )),
        Response::Refused { reason } => Err(reason),
        _ => Err(format!(
            "{name} didn't say what folders the project has. Update Project Transfer on both \
             computers."
        )),
    }
}
