use super::*;
use crate::model::Project;
use uuid::Uuid;

pub(super) fn sent(states: &[State]) -> Sent {
    let item = |state: &State| SentItem {
        kind: Kind::New,
        project: Uuid::from_u128(9),
        project_name: "Site".into(),
        name: "Lint".into(),
        command: None,
        rejection_reason: String::new(),
        state: *state,
    };
    Sent {
        id: Uuid::from_u128(1),
        to: Uuid::from_u128(2),
        to_name: "Desktop".into(),
        at_ms: 5,
        items: states.iter().map(item).collect(),
        reply: String::new(),
        heard_at_ms: None,
        done_at_ms: None,
        gone: false,
        unpaired: false,
    }
}

fn heard(items: Vec<State>, reply: &str) -> Heard {
    Heard {
        items,
        reply: reply.into(),
        own_reply: None,
        about: Vec::new(),
    }
}

#[test]
fn hearing_a_decision_is_news_once() {
    let made = Uuid::from_u128(77);
    let mut s = sent(&[State::Waiting, State::Waiting]);
    let heard = heard(
        vec![State::Accepted { command: made }, State::Waiting],
        "One now, one later.",
    );
    assert!(s.hear(&heard, 100, &[]));
    assert_eq!(s.items[0].command, Some(made));
    assert_eq!(
        (s.reply.as_str(), s.heard_at_ms),
        ("One now, one later.", Some(100))
    );
    assert!(s.waiting());
    assert_eq!(s.done_at_ms, None);
    assert!(!s.hear(&heard, 110, &[]), "nothing new");
    let done = self::heard(
        vec![State::Accepted { command: made }, State::Rejected],
        "Not that one.",
    );
    assert!(s.hear(&done, 120, &[]));
    assert!(!s.waiting());
    assert_eq!(s.done_at_ms, Some(120));
    assert_eq!(s.word(), "decided");
}

/// The other computer's user may have accepted one since this computer last
/// heard that it waits.
#[test]
fn only_what_the_other_computer_withdrew_counts_as_withdrawn() {
    let accepted = State::Accepted {
        command: Uuid::from_u128(77),
    };
    let mut s = sent(&[State::Waiting, State::Waiting, State::Waiting]);
    let taken_back = heard(vec![accepted, State::Withdrawn, State::Rejected], "");
    assert_eq!(s.hear_withdrawn(&taken_back, 100, &[]), 1);
    assert!(!s.waiting());
    assert_eq!(s.hear_withdrawn(&taken_back, 110, &[]), 0, "only once");
    // Whatever it answers, nothing is counted below none.
    let waits = heard(vec![State::Waiting; 3], "");
    assert_eq!(s.hear_withdrawn(&waits, 120, &[]), 0);
}

#[test]
fn a_late_poll_does_not_reopen_a_withdrawn_proposal() {
    let mut s = sent(&[State::Waiting, State::Waiting]);
    let early = heard(vec![State::Waiting, State::Waiting], "");
    let done = heard(vec![State::Rejected, State::Withdrawn], "Try later.");
    assert_eq!(s.hear_withdrawn(&done, 100, &[]), 1);
    assert!(!s.hear(&early, 110, &[]));
    assert!(!s.waiting());
    assert_eq!(s.reply, "Try later.");
    assert_eq!(s.hear_withdrawn(&done, 120, &[]), 0);
}

#[test]
fn a_proposal_says_where_the_whole_of_it_stands() {
    assert_eq!(sent(&[State::Waiting, State::Rejected]).word(), "waiting");
    assert_eq!(
        sent(&[State::Withdrawn, State::Withdrawn]).word(),
        "withdrawn"
    );
    assert_eq!(sent(&[State::Withdrawn, State::Rejected]).word(), "decided");
    let mut gone = sent(&[State::Waiting]);
    gone.gone = true;
    assert_eq!(gone.word(), "gone");
    assert!(!gone.waiting());
}

#[test]
fn states_and_kinds_are_said_as_the_api_says_them() {
    let words: Vec<&str> = [
        State::Waiting,
        State::Accepted {
            command: Uuid::nil(),
        },
        State::Rejected,
        State::Withdrawn,
        State::TurnedAway,
    ]
    .iter()
    .map(|s| s.word())
    .collect();
    assert_eq!(
        words,
        [
            "waiting",
            "accepted",
            "rejected",
            "withdrawn",
            "turned_away"
        ]
    );
    let kinds: Vec<&str> = [Kind::New, Kind::Change, Kind::PullFiles]
        .iter()
        .map(|k| k.word())
        .collect();
    assert_eq!(kinds, ["new", "change", "pull_files"]);
}

/// The other computer may be changed to send anything: what this one
/// keeps of its reply, shows and logs is held to the rules the reply
/// travels by.
#[test]
fn what_the_other_computer_replies_is_held_to_the_rules_here() {
    let mut s = sent(&[State::Waiting]);
    let reply = format!(
        "ok\u{202E}gnp.exe\nINFO forged line\u{1b}[2J{}",
        "x".repeat(2_000_000)
    );
    let extra = heard(vec![State::Rejected, State::Rejected], &reply);
    s.hear(&extra, 2, &[]);
    assert_eq!(s.reply.chars().count(), MAX_REPLY_CHARS);
    assert!(
        s.reply.starts_with("okgnp.exe INFO forged line[2Jxxx"),
        "{}",
        &s.reply[..40]
    );
    assert_eq!(s.items.len(), 1, "no more items than were sent");
    assert_eq!(s.items[0].state, State::Rejected);
}

#[test]
fn what_the_proposing_computer_hears_is_each_items_state_and_the_reply() {
    let r = Received {
        id: Uuid::from_u128(1),
        from: Uuid::from_u128(2),
        from_name: "Laptop".into(),
        at_ms: 5,
        items: vec![Item {
            options: Default::default(),
            project: Uuid::from_u128(9),
            note: String::new(),
            reason: String::new(),
            what: What::PullFiles,
            rejection_reason: String::new(),
            state: State::Rejected,
            problem: None,
        }],
        reply: "Ask me first.".into(),
        done_at_ms: Some(9),
    };
    assert!(!r.waiting());
    let heard = r.heard(&[]);
    assert_eq!(
        (heard.items, heard.reply.as_str()),
        (vec![State::Rejected], "Ask me first.")
    );
    let about = &heard.about[0];
    assert_eq!(
        (about.kind, about.name.as_str()),
        (Kind::PullFiles, "Pull files")
    );
}

/// Once nothing of it waits, a proposal keeps what is said of it and its
/// limits count, not what it proposed: a program that proposes and
/// withdraws all day can't fill the file.
#[test]
fn a_proposal_done_with_keeps_only_what_is_said_of_it() {
    let lint = Item {
        options: Default::default(),
        project: Uuid::from_u128(9),
        note: String::new(),
        reason: "So it lints.".into(),
        what: What::New(NewCommand {
            label: "Lint".into(),
            line: "make lint\n".repeat(1000),
            description: "Lints it.".into(),
            types: Vec::new(),
        }),
        rejection_reason: String::new(),
        state: State::Withdrawn,
        problem: None,
    };
    let mut r = Received {
        id: Uuid::from_u128(1),
        from: Uuid::from_u128(2),
        from_name: "Laptop".into(),
        at_ms: 5,
        items: vec![lint],
        reply: String::new(),
        done_at_ms: None,
    };
    r.finish(70);
    assert_eq!(r.done_at_ms, Some(70));
    let item = &r.items[0];
    assert_eq!((item.reason.as_str(), item.state), ("", State::Withdrawn));
    let What::New(n) = &item.what else { panic!() };
    assert_eq!(
        (n.label.as_str(), n.line.as_str(), n.description.as_str()),
        ("Lint", "", "")
    );
    assert_eq!(r.heard(&[]).about[0].name, "Lint");
    r.finish(90);
    assert_eq!(r.done_at_ms, Some(70), "done once");
}

/// Its user can have revised that. The computer that proposed it hears the
/// new name for as long as it may run the command, to ask for it by that.
#[test]
fn a_new_command_goes_by_the_name_it_was_saved_by() {
    let (from, own) = (Uuid::from_u128(2), Uuid::from_u128(9));
    let mut c = crate::chain::testing::command(7, "Lint pages", "make lint");
    crate::remote_commands::allow(&mut c, &[from], 1);
    let command = c.id;
    let p = Project {
        id: own,
        name: "Site".into(),
        folders: Vec::new(),
        primary: Uuid::nil(),
        commands: vec![c],
        last_transfer: None,
        description: Default::default(),
    };
    let r = Received {
        id: Uuid::from_u128(1),
        from,
        from_name: "Laptop".into(),
        at_ms: 5,
        items: vec![Item {
            options: Default::default(),
            project: own,
            note: String::new(),
            reason: String::new(),
            what: What::New(NewCommand {
                label: "Lint".into(),
                line: "make lint".into(),
                description: String::new(),
                types: Vec::new(),
            }),
            rejection_reason: String::new(),
            state: State::Accepted { command },
            problem: None,
        }],
        reply: String::new(),
        done_at_ms: None,
    };
    let mut all = [p];
    let names = |all: &[Project]| {
        let here = command_name(&r.items[0], all);
        (here, r.heard(all).about[0].name.clone())
    };
    let both = |here: &str, there: &str| (here.to_string(), there.to_string());
    assert_eq!(names(&all), both("Lint pages", "Lint pages"));
    all[0].commands[0].remote = None;
    assert_eq!(names(&all), both("Lint pages", "Lint"));
    all[0].commands.clear();
    assert_eq!(names(&all), both("Lint", "Lint"));
}

#[test]
fn items_are_counted_by_kind() {
    let say = |kinds: &[Kind]| kinds_said(kinds);
    assert_eq!(say(&[Kind::New]), "a new command");
    assert_eq!(say(&[Kind::Change]), "a change to a command");
    assert_eq!(say(&[Kind::PullFiles]), "Pull files for a project");
    assert_eq!(
        say(&[Kind::New, Kind::Change, Kind::New]),
        "2 new commands and 1 change"
    );
    assert_eq!(say(&[Kind::Change, Kind::Change]), "2 changes");
    assert_eq!(
        say(&[Kind::New, Kind::PullFiles, Kind::Change]),
        "1 new command, 1 change and Pull files"
    );
    assert_eq!(
        say(&[Kind::PullFiles, Kind::PullFiles]),
        "Pull files for 2 projects"
    );
}
