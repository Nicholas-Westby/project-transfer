//! Refusing to install the app where it can't run.

use anyhow::{Result, bail};

/// The app's own check, so that the two never differ.
#[path = "../../src/processor/needs.rs"]
mod needs;

/// Before the build, which takes minutes, and before anything is replaced.
pub fn check() -> Result<()> {
    if needs::met() {
        return Ok(());
    }
    bail!("{}", refusal())
}

/// On one line: an update shows the line of this output that starts with
/// "Error" (`failure_line` in src/update/run.rs).
fn refusal() -> String {
    format!(
        "{}. {} Nothing was installed, and a copy already here was left as it is.",
        needs::HEADLINE,
        needs::DETAIL
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_refusal_is_one_line_that_says_what_is_needed() {
        let said = refusal();
        assert!(!said.contains('\n'), "{said}");
        assert!(said.contains("processor. "), "{said}");
        assert!(said.ends_with("left as it is."), "{said}");
        // Where the tests run, so does the app.
        check().unwrap();
    }
}
