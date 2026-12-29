use super::*;

fn note(text: &str) -> Note {
    Note {
        name: "Plan".into(),
        text: text.into(),
    }
}

fn laptop() -> Author {
    Author::Computer {
        id: Uuid::from_u128(1),
        name: "Laptop".into(),
    }
}

fn texts(e: &Entry) -> Vec<&str> {
    e.versions().map(|v| v.note.text.as_str()).collect()
}

#[test]
fn each_change_keeps_what_the_note_held_before() {
    let mut e = Entry::new(laptop(), note("Mint"), vec![], 1);
    assert_eq!(e.origin, Some(Uuid::from_u128(1)));
    e.write(Author::User, note("Basil"), vec![], 2);
    e.write(Author::Program, note("Thyme"), vec![], 3);
    assert_eq!(texts(&e), ["Mint", "Basil", "Thyme"]);
    let numbers: Vec<_> = e.versions().map(|v| (v.number, v.at_ms)).collect();
    assert_eq!(numbers, [(1, 1), (2, 2), (3, 3)]);
    assert_eq!(e.version(2).unwrap().by, Author::User);
    assert!(e.version(4).is_none());
    assert!(e.holds(&note("Thyme"), &[]) && !e.holds(&note("Basil"), &[]));
}

#[test]
fn a_version_that_is_back_is_still_by_whoever_wrote_it() {
    let mut e = Entry::new(laptop(), note("Mint"), vec![], 1);
    e.write(Author::User, note("Basil"), vec![], 2);
    assert!(e.bring_back(1, 3));
    assert_eq!(texts(&e), ["Mint", "Basil", "Mint"]);
    assert_eq!((e.now.number, &e.now.by), (3, &laptop()));
    assert_eq!(e.now.again, Some(1));
    // It is what the note holds already.
    assert!(e.bring_back(1, 4));
    assert_eq!(e.now.number, 3);
    // Brought back again, it is again the one that was written.
    e.write(Author::User, note("Basil"), vec![], 5);
    assert!(e.bring_back(3, 6));
    assert_eq!(e.now.again, Some(1));
    assert!(!e.bring_back(9, 7));
}

/// Files made room for newer ones, and one of the versions had nothing else.
#[test]
fn a_version_comes_back_as_what_is_left_of_it() {
    let mut e = Entry::new(Author::Program, note("Mint"), vec![], 1);
    e.write(Author::Program, note(""), vec![], 2);
    e.write(Author::Program, note("Basil"), vec![], 3);
    for v in &mut e.earlier {
        Arc::make_mut(v).files_gone = true;
    }
    assert!(!e.bring_back(2, 4));
    assert_eq!(e.now.number, 3);
    assert!(e.bring_back(1, 5) && e.now.files_gone);
    assert_eq!(texts(&e), ["Mint", "", "Basil", "Mint"]);
}

#[test]
fn the_oldest_go_first_but_what_its_user_wrote_goes_last() {
    let mut e = Entry::new(Author::User, note("Mine"), vec![], 0);
    for n in 0..3 * MAX_EARLIER {
        e.write(laptop(), note(&n.to_string()), vec![], 1);
    }
    assert_eq!(e.earlier.len(), MAX_EARLIER);
    assert_eq!(e.earlier[0].note.text, "Mine");
    // As many of its user's own: what another computer sends pushes out
    // none of them, and is itself what goes.
    for n in 0..=MAX_EARLIER {
        e.write(Author::User, note(&format!("Mine {n}")), vec![], 2);
    }
    let mine = |e: &Entry| e.versions().filter(|v| v.by == Author::User).count();
    assert_eq!(mine(&e), MAX_EARLIER + 1);
    for n in 0..5 {
        e.write(laptop(), note(&n.to_string()), vec![], 3);
        assert_eq!(mine(&e), MAX_EARLIER + 1);
        assert!(e.earlier.len() <= MAX_EARLIER + 1);
    }
    e.write(Author::User, note("The last"), vec![], 4);
    assert_eq!(e.earlier.len(), MAX_EARLIER);
}

#[test]
fn long_texts_take_only_so_much() {
    let long = "x".repeat(super::super::MAX_BYTES);
    let mut e = Entry::new(Author::Program, note(&long), vec![], 0);
    for n in 0..40 {
        e.write(
            Author::Program,
            note(&format!("{n}{}", &long[2..])),
            vec![],
            1,
        );
    }
    let bytes: usize = e.earlier.iter().map(|v| v.note.text.len()).sum();
    assert!(
        bytes <= MAX_EARLIER_BYTES && e.earlier.len() >= 15,
        "{bytes}"
    );
    assert_eq!(e.now.number, 41);
}

#[test]
fn what_an_unpaired_computer_wrote_goes_and_the_rest_stays() {
    let peer = Uuid::from_u128(1);
    let mut sent = Entry::new(laptop(), note("Mint"), vec![], 1);
    assert!(!sent.clone().forget(peer), "nothing else is in it");
    sent.write(Author::User, note("Basil"), vec![], 2);
    sent.write(laptop(), note("Thyme"), vec![], 3);
    assert!(sent.forget(peer));
    assert_eq!(texts(&sent), ["Basil"]);
    assert_eq!(sent.origin, None);
    // A number is never used twice: a program may go by it.
    sent.write(Author::Program, note("Sage"), vec![], 4);
    assert_eq!(sent.now.number, 4);
    let mut other = Entry::new(Author::User, note("Mine"), vec![], 1);
    assert!(other.forget(peer) && other.now.number == 1);
}
