use super::*;
use crate::command_text::CommandText;
use crate::proposals::Change;

/// A change of `Build`, called `was` here, as the sheet shows it.
fn shown(was: &str) -> Shown {
    Shown {
        before: Some(CommandText::new(was, "make")),
        after: CommandText::new(was, "make all"),
        hash: "shown".into(),
        gone: Vec::new(),
        chain: None,
    }
}

fn change() -> What {
    What::Change(Change::default())
}

/// The name it has is its user's to keep, however long and whatever is in
/// it: the proposal is about the rest.
#[test]
fn a_revision_may_leave_the_name_as_it_is() {
    for was in [
        "n".repeat(120),
        "Build\u{200B}it".into(),
        "Build  it".into(),
    ] {
        let s = shown(&was);
        let mut draft = Revision::new(&s, &Default::default(), false);
        draft.text.line = "make it".into();
        let saved = draft.check(&change(), &s, &[]).unwrap();
        assert_eq!((saved.label, saved.line), (was, "make it".to_string()));
    }
}

#[test]
fn a_name_given_in_a_revision_is_held_to_the_rules_for_one() {
    let s = shown(&"n".repeat(120));
    let mut draft = Revision::new(&s, &Default::default(), false);
    let mut check = |label: &str| {
        draft.text.label = label.into();
        draft.check(&change(), &s, &[]).map(|saved| saved.label)
    };
    let long = "The name is over 100 characters. Give it a shorter one.";
    assert_eq!(check(&"n".repeat(119)), Err(long.to_string()));
    assert!(check("Build\u{200B}it").unwrap_err().contains("U+200B"));
    assert!(check("Pull files").unwrap_err().contains("built in"));
    assert_eq!(check(" Build  it "), Ok("Build it".to_string()));
}
