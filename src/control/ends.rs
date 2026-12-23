//! Which computer the files of a pull or a push come from and which they go
//! to, in the control API's list and its answers. `pull` and `push` alone
//! say it only to a program that knows whose pull or push it is.

use crate::model::{Direction, InstanceId};
use serde_json::{Value, json};

/// A computer as the API names it.
#[derive(Clone, Debug, PartialEq)]
pub struct End {
    pub id: InstanceId,
    pub name: String,
}

/// Adds both ends to `entry`, of a pull from `there` to this computer,
/// `here`, or a push the other way.
pub fn with_ends(mut entry: Value, direction: Direction, here: &End, there: &End) -> Value {
    let (from, to) = match direction {
        Direction::Pull => (there, here),
        Direction::Push => (here, there),
    };
    entry["from"] = json!(from.name);
    entry["from_id"] = json!(from.id);
    entry["to"] = json!(to.name);
    entry["to_id"] = json!(to.id);
    entry
}

#[cfg(test)]
#[path = "ends_tests.rs"]
mod tests;
