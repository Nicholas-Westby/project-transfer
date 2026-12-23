//! How long a run may take for a test that lets a program's time run out.

use crate::api_support::Api;
use crate::remote_support::Pair;
use project_transfer::model::ProjectId;
use serde_json::json;
use std::time::Instant;

/// Seconds in which a command on the host starts and prints for a program,
/// as busy as this computer is now: several times what one just took. A
/// fixed time is too short on a busy computer or makes every run wait.
/// Within what the HTTP client allows.
pub fn time_to_print(pair: &Pair, api: &Api, project: ProjectId) -> u64 {
    pair.offered(project, "Quick", "echo quick");
    let asked = Instant::now();
    let (status, ran) = api.run(json!({ "command": "Quick" }));
    assert_eq!((status, &ran["exit_code"]), (200, &json!(0)), "{ran}");
    (1 + (asked.elapsed().as_secs_f64() * 4.0).ceil() as u64).min(25)
}
