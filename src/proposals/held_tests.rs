use super::*;
use crate::proposals::check::tests::{SITE, site};
use uuid::Uuid;

/// Laptop asks Desk.
const ASKS: Between = Between {
    asker: "1a",
    asked: "2b",
};

fn has(held: &[Held], between: Between) -> bool {
    !both_have(&[site()], held, between).is_empty()
}

#[test]
fn a_folder_of_the_project_shows_that_a_computer_has_it() {
    let p = site();
    let shown = Held::show(&p, ASKS);
    assert_eq!(both_have(&[p], std::slice::from_ref(&shown), ASKS), [SITE]);
    // One in common is enough: the other computer may have added its own.
    let sign = shown.folders[0];
    let of = |project, folders: &[Sign]| Held {
        project,
        folders: folders.to_vec(),
    };
    let other = ASKS.sign(Uuid::from_u128(77));
    assert!(has(&[of(SITE, &[other, sign])], ASKS));
    for not in [
        vec![],
        vec![of(SITE, &[])],
        vec![of(SITE, &[other])],
        vec![of(Uuid::from_u128(77), &[sign])],
    ] {
        assert!(!has(&not, ASKS), "{not:?}");
    }
}

/// A computer that is asked may only claim the project. What it hears must
/// neither give the folder's id away nor pass for its own when it asks in
/// turn, here or on a third computer.
#[test]
fn what_shows_it_to_one_computer_is_of_no_use_to_that_computer() {
    let p = site();
    let sent = [Held::show(&p, ASKS)];
    let id = p.primary;
    for given_away in [id.to_string(), id.simple().to_string()] {
        assert!(!serde_json::to_string(&sent).unwrap().contains(&given_away));
    }
    assert!(has(&sent, ASKS));
    for (asker, asked) in [
        ("2b", "1a"),
        ("2b", "3c"),
        ("1a", "3c"),
        ("3c", "2b"),
        ("1a2", "b"),
    ] {
        let turned = Between { asker, asked };
        assert!(!has(&sent, turned), "{turned:?}");
    }
}

/// What can't be a sign, such as the folder's own id, takes no room here.
#[test]
fn a_sign_travels_as_its_digits_and_nothing_else_is_read_as_one() {
    let sent = serde_json::to_string(&Held::show(&site(), ASKS)).unwrap();
    let digits = String::from(ASKS.sign(site().primary));
    assert_eq!(digits.len(), 64);
    assert!(sent.contains(&digits), "{sent}");
    let read = |text: &str| serde_json::from_str::<Held>(&sent.replace(&digits, text));
    assert!(has(&[read(&digits).unwrap()], ASKS));
    let id = site().primary.to_string();
    for not in [
        "",
        &id,
        &digits[1..],
        &format!("{digits}0"),
        &"g".repeat(64),
    ] {
        assert!(read(not).is_err(), "{not:?}");
    }
}

/// The other computer says how many signs it sends, so a wrong one must
/// not cost this computer a hash.
#[test]
fn a_great_many_wrong_signs_are_read_quickly() {
    let held = [Held {
        project: SITE,
        folders: vec![Sign([0; 32]); 500_000],
    }];
    let began = std::time::Instant::now();
    assert!(!has(&held, ASKS));
    let took = began.elapsed();
    assert!(took < std::time::Duration::from_secs(1), "{took:?}");
}
