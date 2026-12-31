use super::super::kept::Kept;
use super::super::tests::{folder, manifest, settled};
use super::super::went::tests::passed;
use super::*;
use crate::transfer::baseline::fingerprint;

fn broke_off(kept: &mut Kept, asked: Asked) {
    kept.broke_off(HashMap::from([(folder(), asked)]));
}

fn to_go(all: &[(&str, u64)]) -> Asked {
    let gone = all.iter().map(|(rel, files)| (rel.to_string(), *files));
    Asked {
        gone: gone.collect(),
        ..Default::default()
    }
}

#[test]
fn a_file_whose_pass_broke_off_counts_once_it_is_found_there() {
    let mut kept = Kept::default();
    let sent = Asked {
        files: HashMap::from([("plan.md".into(), fingerprint("plan.md", 5, 300))]),
        ..Default::default()
    };
    broke_off(&mut kept, sent);
    // It goes on being written to here.
    let here = manifest(&[("plan.md", 6, 400)]);
    let arrived = manifest(&[("plan.md", 5, 300)]);
    let (both, found) = settled(&kept, &[], &here, &arrived, &[]);
    assert!(both.holds("plan.md", 5, 300));
    // The one that is there is another one.
    let other = manifest(&[("plan.md", 5, 301)]);
    let (both, none) = settled(&kept, &[], &here, &other, &[]);
    assert!(!both.holds("plan.md", 5, 301));
    // The next pass that comes to its end tells of it, and only that one.
    kept.learned(&none);
    assert!(kept.late().is_empty());
    kept.learned(&found);
    kept.learned(&none);
    let late = kept.late();
    let [l] = late.as_slice() else {
        panic!("{late:?}")
    };
    assert_eq!((l.rel.as_str(), l.gone, l.done), ("plan.md", None, true));
    assert!(kept.late().is_empty());
}

/// Its drive there is unplugged for a while, or an empty folder is in its
/// place.
#[test]
fn what_broke_off_is_told_once_its_folder_is_back() {
    let mut kept = Kept::default();
    broke_off(&mut kept, to_go(&[("old/", 45)]));
    let here = manifest(&[("plan.md", 5, 300)]);
    let held = [("plan.md", 5, 300)];
    let (_, away) = settled(&kept, &held, &here, &manifest(&[]), &[]);
    kept.learned(&away);
    assert!(kept.late().is_empty());
    for told in [1, 0] {
        let (_, back) = settled(&kept, &held, &here, &here, &[]);
        kept.learned(&back);
        assert_eq!(kept.late().len(), told);
    }
}

/// What a pass that broke off had to go, with the files in each, and what is
/// there by the look after it.
type Broke<'a> = (&'a [(&'a str, u64)], &'a [&'a str]);

/// `goes` is what the last pass, which came to its end, took.
fn tells(broke: &[Broke], goes: &[(&str, u64)]) -> Vec<(String, u64)> {
    let mut kept = Kept::default();
    let none = manifest(&[]);
    for (asked, there) in broke {
        broke_off(&mut kept, to_go(asked));
        let there: Vec<_> = there.iter().map(|rel| (*rel, 1, 10)).collect();
        let (_, record) = settled(&kept, &[], &none, &manifest(&there), &[]);
        kept.learned(&record);
    }
    let mut p = passed(Vec::new(), Vec::new(), Vec::new());
    let went = goes.iter().map(|(rel, files)| Went {
        folder: folder(),
        place: None,
        rel: rel.to_string(),
        edit: Edit::Removed,
        files: *files,
    });
    p.went = went.collect();
    told(&mut p, kept.late());
    assert!(p.went.iter().all(|w| w.edit == Edit::Removed));
    let mut all: Vec<_> = p.went.into_iter().map(|w| (w.rel, w.files)).collect();
    all.sort();
    all
}

/// The other computer goes on with a large folder once the connection is
/// gone, and nobody but the pass that broke off asked for that.
#[test]
fn what_went_although_its_pass_broke_off_is_told_with_the_next_one() {
    let old = [("old/".to_owned(), 45)];
    let asked: &[(&str, u64)] = &[("old/", 45), ("a.txt", 1)];
    let one = |there: &'static [&'static str]| tells(&[(asked, there)], &[]);
    assert_eq!(one(&[]), [("a.txt".to_owned(), 1), old[0].clone()]);
    // `old` itself is on the list for as long as anything is in it.
    assert_eq!(one(&["a.txt"]), old);
    assert!(one(&["a.txt", "old"]).is_empty());
    // The rest of it goes with the pass after, or with the one after that.
    let part: Broke = (&[("old/", 45)], &["old"]);
    assert_eq!(tells(&[part], &[("old/", 20)]), old);
    let rest: Broke = (&[("old/", 20)], &[]);
    assert_eq!(tells(&[part, rest], &[]), old);
}
