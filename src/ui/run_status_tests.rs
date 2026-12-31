use super::*;
use crate::core::OutputLine;

fn run(status: RunStatus, asked_by: Option<&str>) -> CommandRun {
    CommandRun {
        id: uuid::Uuid::new_v4(),
        lines: Vec::new(),
        status,
        input: None,
        asked_by: asked_by.map(str::to_string),
        by_program: false,
        waiting: false,
        gated: false,
        sending: None,
        at: None,
        clock: RunClock::default(),
        state: None,
    }
}

#[test]
fn a_runs_status_says_where_it_runs_and_who_asked() {
    use RunStatus::{Exited, Failed, Running};
    let laptop = Some("Laptop");
    assert_eq!(status(&run(Running, None), None), "Running…");
    assert_eq!(status(&run(Running, laptop), None), "Running for Laptop…");
    assert_eq!(
        status(&run(Running, None), Some("Desktop")),
        "Running on Desktop…"
    );
    // Asked for, and not yet started there: an earlier run may be in
    // its way.
    let waiting = CommandRun {
        waiting: true,
        ..run(Running, None)
    };
    assert_eq!(
        status(&waiting, Some("Desktop")),
        "Waiting to start on Desktop…"
    );
    let sending = CommandRun {
        sending: Some((2_100_000, 4_200_000)),
        ..waiting.clone()
    };
    assert_eq!(
        status(&sending, Some("Desktop")),
        "Sending files to Desktop: 2.1 MB of 4.2 MB…"
    );
    // All of them there, and an earlier run of it still under way.
    let sent = CommandRun {
        sending: Some((4_200_000, 4_200_000)),
        ..waiting.clone()
    };
    assert_eq!(
        status(&sent, Some("Desktop")),
        "Waiting to start on Desktop…"
    );
    let mut copying = CommandRun::copying(4_200_000);
    assert_eq!(status(&copying, None), "Copying files (4.2 MB)…");
    copying.sending = Some((1_000_000, 4_200_000));
    assert_eq!(status(&copying, None), "Copying files: 1.0 MB of 4.2 MB…");
    assert_eq!(
        status(&run(Exited(Some(2)), None), None),
        "Finished with exit code 2"
    );
    assert_eq!(
        status(&run(Exited(None), laptop), None),
        "Stopped · asked by Laptop"
    );
    let failed = run(Failed("It could not start.".into()), laptop);
    assert_eq!(status(&failed, None), "It could not start.");
}

/// A chain's output ends with why its last step failed.
#[test]
fn a_reason_that_stands_right_above_is_not_said_again() {
    let why = "Nothing was copied, as Laptop has changes of its own.";
    let mut failed = run(RunStatus::Failed(why.into()), None);
    failed.clock = RunClock::at(Duration::from_secs(2));
    let whole = status(&failed, None);
    assert!(whole.starts_with("Failed after ") && whole.ends_with(why));
    failed.lines = vec![OutputLine::new(true, "Something else.")];
    assert_eq!(status_under(&failed, None), whole);
    failed.lines.push(OutputLine::new(true, why));
    let short = whole.split_once(": ").unwrap().0;
    assert_eq!(status_under(&failed, None), short);
}

/// The room for them is small, and a name cut short tells nobody apart.
#[test]
fn a_row_says_in_few_words_how_it_went_and_for_whom() {
    use RunStatus::{Exited, Failed, Running};
    let why = "It could not start.";
    for (status, own, asked) in [
        (Running, "Running…", "Running for Laptop…"),
        (Exited(Some(0)), "Finished", "Finished for Laptop"),
        (
            Exited(Some(3)),
            "Failed with exit code 3",
            "Failed for Laptop",
        ),
        (Exited(None), "Stopped", "Stopped for Laptop"),
        (Failed(why.into()), "Failed", "Failed for Laptop"),
    ] {
        assert_eq!(brief(&run(status.clone(), None), false), own);
        assert_eq!(brief(&run(status, Some("Laptop")), false), asked);
    }
}

/// Its user has to approve it there first, which nothing else here says
/// while the run doesn't start.
#[test]
fn a_run_that_needs_approval_there_says_what_it_waits_for() {
    let gated = CommandRun {
        waiting: true,
        gated: true,
        ..run(RunStatus::Running, None)
    };
    let said = |run: &CommandRun| status(run, Some("Desktop"));
    assert_eq!(said(&gated), "Waiting for approval on Desktop…");
    let sending = CommandRun {
        sending: Some((1_000_000, 4_200_000)),
        ..gated.clone()
    };
    assert_eq!(
        said(&sending),
        "Sending files to Desktop: 1.0 MB of 4.2 MB…"
    );
    let approved = CommandRun {
        waiting: false,
        ..gated
    };
    assert_eq!(said(&approved), "Running on Desktop…");
}

/// `run`, `millis` after it started.
fn after(millis: u64, run: CommandRun) -> CommandRun {
    let clock = RunClock::at(Duration::from_millis(millis));
    CommandRun { clock, ..run }
}

#[test]
fn a_run_that_goes_on_shows_a_clock_in_whole_seconds() {
    use RunStatus::Running;
    let laptop = Some("Laptop");
    assert_eq!(
        status(&after(25_999, run(Running, None)), None),
        "Running · 25s…"
    );
    assert_eq!(
        status(&after(65_400, run(Running, None)), Some("Desktop")),
        "Running on Desktop · 1m5s…"
    );
    assert_eq!(
        status(&after(12, run(Running, laptop)), None),
        "Running for Laptop · 0s…"
    );
}

#[test]
fn a_run_that_ended_says_how_long_it_took() {
    use RunStatus::{Exited, Failed};
    let laptop = Some("Laptop");
    assert_eq!(
        status(&after(325_400, run(Exited(Some(0)), laptop)), None),
        "Finished with exit code 0 in 5m25s400ms · asked by Laptop"
    );
    assert_eq!(
        status(&after(12_400, run(Exited(None), None)), Some("Desktop")),
        "Stopped after 12s400ms"
    );
    let lost = run(Failed("Desktop hung up.".into()), None);
    assert_eq!(
        status(&after(7, lost), Some("Desktop")),
        "Failed after 7ms: Desktop hung up."
    );
}

/// The step stands first, so the time says whose it is.
#[test]
fn a_chains_clock_is_for_all_of_it() {
    let chain = CommandRun {
        at: Some("Running 2.1 Build · try 3 of at most 5".into()),
        ..run(RunStatus::Running, Some("Laptop"))
    };
    let mut chain = after(65_400, chain);
    assert_eq!(
        status(&chain, None),
        "Running 2.1 Build · try 3 of at most 5 · for Laptop · 1m5s in all…"
    );
    chain.status = RunStatus::Exited(Some(1));
    assert_eq!(
        status(&chain, None),
        "Finished with exit code 1 in 1m5s400ms · asked by Laptop"
    );
}

/// Files on their way are no time of the run's.
#[test]
fn a_run_shows_no_clock_while_its_files_travel() {
    let sending = CommandRun {
        sending: Some((2_100_000, 4_200_000)),
        waiting: true,
        ..run(RunStatus::Running, None)
    };
    assert_eq!(
        status(&after(1_000, sending), Some("Desktop")),
        "Sending files to Desktop: 2.1 MB of 4.2 MB…"
    );
    let copying = after(1_000, CommandRun::copying(4_200_000));
    assert_eq!(status(&copying, None), "Copying files (4.2 MB)…");
}

#[test]
fn a_chain_says_which_step_it_is_at_until_it_ends() {
    let mut chain = CommandRun {
        at: Some("Running 2.1 Build · try 3 of at most 5".into()),
        ..run(RunStatus::Running, None)
    };
    assert_eq!(
        status(&chain, None),
        "Running 2.1 Build · try 3 of at most 5…"
    );
    assert_eq!(
        status(&chain, Some("Desktop")),
        "Running 2.1 Build · try 3 of at most 5 · on Desktop…"
    );
    chain.asked_by = Some("Laptop".into());
    assert_eq!(
        status(&chain, None),
        "Running 2.1 Build · try 3 of at most 5 · for Laptop…"
    );
    // The files a step takes are copied in before it starts.
    chain.sending = Some((0, 4_200_000));
    assert_eq!(status(&chain, None), "Copying files (4.2 MB)…");
    chain.sending = None;
    chain.status = RunStatus::Exited(Some(0));
    assert_eq!(
        status(&chain, None),
        "Finished with exit code 0 · asked by Laptop"
    );
}

/// A continuous push goes on for hours, and says itself how it stands.
#[test]
fn one_that_goes_on_until_it_is_stopped_says_how_long_it_was_on() {
    use RunStatus::{Exited, Failed, Running};
    let on = |status, words: &str, look| {
        let how = HowOn {
            words: words.into(),
            look,
        };
        let run = CommandRun {
            state: Some(how),
            ..run(status, None)
        };
        after(5_105_400, run)
    };
    let goes = on(Running, "On · 14 pushes", false);
    assert_eq!(status(&goes, None), "On · 14 pushes · 1h25m5s");
    assert_eq!(status_untimed(&goes, None), "On · 14 pushes");
    assert_eq!(brief(&goes, false), "On · 14 pushes");
    let ended = on(
        Exited(None),
        "Stopped at 15:04: nothing changed for 1 hour",
        false,
    );
    assert_eq!(
        status(&ended, None),
        "Stopped at 15:04: nothing changed for 1 hour · on for 1h25m5s"
    );
    assert_eq!(status_untimed(&ended, None), status(&ended, None));
    let failed = on(Failed("Gone.".into()), "Stopped at 15:04: it is gone", true);
    assert_eq!(brief(&failed, false), "Stopped at 15:04: it is gone");
    // Each sign has a shape of its own, as nothing else tells them apart.
    let away = on(Running, "On · computer can't be reached", true);
    let signs = [&goes, &away, &run(Running, None), &ended, &failed].map(sign);
    assert_eq!(signs, ["↻", "!", "…", "■", "×"]);
    let pal = *Palette::look(crate::ui::theme::Look::Dark);
    assert_eq!(color(&goes, pal), pal.route);
    assert_eq!(color(&away, pal), pal.changed);
    assert_eq!(color(&failed, pal), pal.removed);
}
