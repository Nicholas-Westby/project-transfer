use super::*;
use crate::transfer::check::Newer;

fn checked(found: Result<Found, String>) -> Checked {
    Checked {
        at_ms: 0,
        found,
        list: Default::default(),
    }
}

fn standing(here: u64, there: u64, description: Option<Side>) -> Standing {
    let n = Newer {
        here,
        there,
        description,
    };
    Standing::of(Some(&checked(Ok(Found::Newer(n)))), "Desktop")
}

#[test]
fn a_row_says_what_can_go_which_way() {
    assert_eq!(
        standing(5, 2, None).words("Desktop"),
        "5 to push, 2 to pull"
    );
    let described = standing(0, 0, Some(Side::There)).words("Desktop");
    assert_eq!(described, "Description to pull");
    assert_eq!(standing(0, 0, None), Standing::Same);
    let failed = checked(Err("No".into()));
    assert_eq!(Standing::of(Some(&failed), "Desktop"), Standing::Failed);
    let new = checked(Ok(Found::NotThere { files: 3 }));
    let words = Standing::of(Some(&new), "Desktop").words("Desktop");
    assert_eq!(words, "Not on Desktop yet");
}

#[test]
fn the_heading_is_the_answer() {
    let say = |all: &[Standing]| heading(all, "Desktop");
    let (same, none, failed) = (Standing::Same, Standing::Unchecked, Standing::Failed);
    let differs = standing(1, 0, None);
    let some = [same.clone(), differs.clone(), failed.clone()];
    assert_eq!(say(&some), "1 project of 3 differs from Desktop");
    let all = |n: usize| vec![differs.clone(); n];
    assert_eq!(say(&all(1)), "This project differs from Desktop");
    assert_eq!(say(&all(2)), "Both projects differ from Desktop");
    assert_eq!(say(&all(3)), "All 3 projects differ from Desktop");
    let match_it = |n: usize| say(&vec![same.clone(); n]);
    assert_eq!(match_it(1), "This project matches Desktop");
    assert_eq!(match_it(2), "Both projects match Desktop");
    assert_eq!(match_it(3), "All 3 projects match Desktop");
    assert_eq!(
        say(&[same.clone(), failed]),
        "1 project couldn't be compared"
    );
    // Never that all match while one wasn't looked at.
    let part = [same, none.clone()];
    assert_eq!(say(&part), "1 of 2 projects checked, all match");
    assert_eq!(say(&[none]), "Not checked yet");
}
