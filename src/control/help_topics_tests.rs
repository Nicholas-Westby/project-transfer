//! The short version of the help and its parts: what a program is sent to
//! is there, and what the short version says to do is what the API takes.

use super::tests::text;
use super::*;
use crate::control::query::Query;
use crate::control::run::RunBody;

fn info() -> Info<'static> {
    Info {
        url: "http://127.0.0.1:50123",
        file: Path::new("/home/me/.local/share/Project Transfer/control-api.json"),
        computer: "Studio Amber Otter",
    }
}

fn topics(query: &str) -> String {
    let part = Part::read(query).unwrap_or_else(|e| panic!("{query}: {}", e.why()));
    part_of(&part, &info())
}

#[test]
fn every_part_of_the_text_has_a_topic_and_each_topic_a_part() {
    let text = text();
    let headings: Vec<&str> = text.lines().filter_map(|l| l.strip_prefix("## ")).collect();
    let named: Vec<&str> = TOPICS.iter().map(|(_, heading)| *heading).collect();
    assert_eq!(named, headings);
    // Together they are the whole text after its introduction.
    let all: Vec<String> = TOPICS
        .iter()
        .map(|(word, _)| topics(&format!("topic={word}")))
        .collect();
    let from = text.find("## ").unwrap();
    assert_eq!(all.concat(), text[from..]);
}

#[test]
fn several_topics_come_together_in_the_order_they_are_asked_for() {
    let both = topics("topic=types,%20Run");
    let (types, run) = (both.find("## Input types"), both.find("## Run a command"));
    assert_eq!(types, Some(0));
    assert!(run > types, "{both}");
    assert_eq!(both.matches("\n## ").count(), 1, "{both}");
    let why = Part::read("topic=run,deploy").unwrap_err();
    assert_eq!(why.status, 404);
    assert!(why.why().contains("no topic `deploy`"), "{}", why.why());
    assert!(why.why().contains("commands, run, files"), "{}", why.why());
}

#[test]
fn the_whole_text_comes_unless_less_is_asked_for() {
    assert_eq!(topics(""), text());
    let short = topics("brief");
    assert_eq!(short, in_short(&info()));
    assert!(short.contains("it is called \"Studio Amber Otter\""));
    assert!(
        !short.contains("{file") && !short.contains("{url}"),
        "{short}"
    );
    assert!(Part::read("section=run").is_err());
}

/// An assistant is given this one and nothing else.
#[test]
fn the_short_version_is_short_and_names_every_topic_it_leaves_out() {
    let words = SHORT.split_whitespace().count();
    assert!(words < 400, "{words} words");
    for (word, _) in TOPICS {
        // It connects by itself, and says what goes for everything.
        let itself = matches!(word, "connect" | "more");
        assert_eq!(SHORT.contains(&format!("`{word}`")), !itself, "{word}");
    }
    // The lines that connect are the ones the whole text has.
    let (short, whole) = (topics("brief"), text());
    let code = |t: &str| {
        let lines = t.lines().filter(|l| l.starts_with("      "));
        lines.map(String::from).collect::<Vec<_>>()
    };
    let whole = code(&whole);
    assert_eq!(code(&short).len(), 4);
    for line in code(&short) {
        assert!(whole.contains(&line), "{line}");
    }
}

#[test]
fn what_the_short_version_says_to_call_is_what_the_api_reads() {
    let short = topics("brief");
    let calls = |has: &str| {
        let mut all = short.split('`').filter(|c| c.starts_with("api "));
        all.find(|c| c.contains(has))
            .unwrap_or_else(|| panic!("{has}"))
    };
    let run = calls("/v1/run");
    let body = run.split('\'').nth(1).unwrap();
    let run = RunBody::read(body.as_bytes()).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(run.length.brief && run.length.last_lines == Some(40));
    let topics = calls("topic=").split('?').nth(1).unwrap();
    assert!(Part::read(topics.trim_end_matches('"')).is_ok());
    let one = calls("command=Build").split('"').nth(1).unwrap();
    assert!(Query::read(one, &["command"]).is_ok());
}
