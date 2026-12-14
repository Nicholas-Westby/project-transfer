//! Refusing to open on a processor the app can't run on, in words, before
//! its crypto is first used and panics there.

mod needs;

/// Fails, once the person has been told what the app needs, when this
/// computer's processor lacks it.
pub fn check() -> anyhow::Result<()> {
    if needs::met() {
        return Ok(());
    }
    crate::cant_open::say(needs::HEADLINE, needs::DETAIL, None);
    anyhow::bail!("{}", needs::HEADLINE)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rest of the tests use the crypto, so they run only where it does.
    #[test]
    fn a_processor_that_runs_the_tests_is_let_through() {
        assert!(needs::met());
        check().unwrap();
    }
}
