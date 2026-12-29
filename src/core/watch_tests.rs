use super::*;
use crate::transfer::changed::Edit;
use crate::transfer::listed::Listed;

const MIN: Duration = Duration::from_secs(60);

#[test]
fn intervals_stay_between_a_minute_and_a_day() {
    assert_eq!(every(0), MIN);
    assert_eq!(every(15), 15 * MIN);
    assert_eq!(every(u32::MAX), 24 * 60 * MIN);
}

/// `here` files of this computer to push, and what a check counted.
fn listed(here: &[&str], there: u64, description: Option<Side>) -> (ProjectId, Changes) {
    let id = uuid::Uuid::from_u128(1);
    let file = |rel: &&str| Listed {
        folder: uuid::Uuid::from_u128(2),
        rel: rel.to_string(),
        edit: Edit::Changed,
    };
    let list = Listing {
        here: here.iter().map(file).collect(),
        ..Default::default()
    };
    let found = Newer {
        here: here.len() as u64,
        there,
        description,
    };
    let checked = Checked {
        at_ms: 0,
        found: Ok(Found::Newer(found)),
        list: Arc::new(list),
    };
    let mut changes = Changes::default();
    changes.checked.insert(id, checked);
    (id, changes)
}

#[test]
fn what_went_is_not_offered_again_before_the_next_check() {
    let seen = |c: &Changes, id, n: usize, description| Seen {
        files: c.checked[&id].list.here[..n].to_vec(),
        description,
        ..Default::default()
    };
    let (id, mut c) = listed(&["a", "b"], 3, None);
    c.went(id, &seen(&c, id, 1, false));
    let left = Newer {
        here: 1,
        there: 3,
        description: None,
    };
    assert_eq!(c.checked[&id].found, Ok(Found::Newer(left)));
    assert_eq!(c.checked[&id].list.here[0].rel, "b");
    // The last of it: both copies match.
    let (id, mut c) = listed(&["a"], 0, Some(Side::Here));
    c.went(id, &seen(&c, id, 1, true));
    assert_eq!(c.checked[&id].found, Ok(Found::Same));
    // A description that stayed is still to send.
    let (id, mut c) = listed(&["a"], 0, Some(Side::Here));
    c.went(id, &seen(&c, id, 1, false));
    assert!(matches!(&c.checked[&id].found, Ok(Found::Newer(n)) if n.description.is_some()));
}

#[test]
fn how_often_reads_like_speech() {
    assert_eq!(how_often(1), "every minute");
    assert_eq!(how_often(5), "every 5 minutes");
    assert_eq!(how_often(60), "every hour");
    assert_eq!(how_often(120), "every 2 hours");
    assert_eq!(how_often(90), "every 90 minutes");
}
