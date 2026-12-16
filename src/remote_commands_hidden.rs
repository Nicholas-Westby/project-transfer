//! What other computers get in place of a script its user hid.

use crate::command_inputs;
use crate::model::Command;

// Older peers discover inputs by parsing the line. A non-executable
// stand-in preserves that contract without sending any script fragments.
pub const HIDDEN: &str = "# Script hidden by host";

pub(crate) fn public_line(c: &Command) -> String {
    if c.hidden() {
        stand_in(&c.line)
    } else {
        c.line.clone()
    }
}

/// Whether `line`, as another computer sent it, is the stand-in and
/// nothing more. A script that only begins with the same comment is its
/// user's own note, and shows whole.
pub(crate) fn stands_in(line: &str) -> bool {
    line == stand_in(line)
}

fn stand_in(line: &str) -> String {
    let mut shown = HIDDEN.to_string();
    for input in command_inputs::inputs(line) {
        shown.push_str(&format!(" ${}", input.var));
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_stand_in_itself_reads_as_hidden() {
        assert_eq!(
            stand_in("deploy \"$INPUT_ENV\" ${env:INPUT_TAG} $INPUT_ENV"),
            "# Script hidden by host $INPUT_ENV $INPUT_TAG"
        );
        for script in ["./deploy.sh", "deploy \"$INPUT_ENV\" $env:INPUT_TAG"] {
            assert!(stands_in(&stand_in(script)), "{script}");
            assert!(!stands_in(script), "{script}");
        }
        // A note of its user's own hides nothing that comes with it.
        assert!(!stands_in("# Script hidden by host\nmake"));
        assert!(!stands_in("# Script hidden by host, or so it says"));
    }
}
