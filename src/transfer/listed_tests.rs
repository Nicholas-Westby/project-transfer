use super::*;
use crate::transfer::changed::Paths;
use uuid::Uuid;

#[test]
fn what_both_changed_is_on_neither_side() {
    let (app, docs) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let mut l = Listing::default();
    l.start(app, "app");
    l.push(Side::Here, Edit::Added, "z.rs");
    l.push_both("a.rs");
    l.push(Side::Here, Edit::Changed, "a.rs");
    l.push_both("same time.rs");
    l.start(docs, "docs");
    l.push(Side::There, Edit::Changed, "a.rs");
    l.push(Side::Here, Edit::Removed, "b.md");
    l.finish();
    let rels = |list: &[Listed]| list.iter().map(|l| l.rel.clone()).collect::<Vec<_>>();
    assert_eq!(rels(&l.here), ["z.rs", "b.md"], "by folder, then by path");
    assert_eq!(
        rels(&l.there),
        ["a.rs"],
        "another folder's file of that path"
    );
    let both: Vec<_> = l.both.iter().map(|(l, s)| (l.rel.as_str(), *s)).collect();
    assert_eq!(both, [("a.rs", Some(Side::Here)), ("same time.rs", None)]);
    assert_eq!(
        (l.counted_twice(Side::Here), l.counted_twice(Side::There)),
        (1, 0)
    );
    assert_eq!(l.place(docs), Some("docs"));
}

#[test]
fn what_went_comes_off_the_list_of_its_folder_alone() {
    let (app, docs) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let mut l = Listing::default();
    for (id, name) in [(app, "app"), (docs, "docs")] {
        l.start(id, name);
        l.push(Side::Here, Edit::Changed, "a.rs");
        l.push(Side::There, Edit::Added, "b.rs");
    }
    l.finish();
    let went = [l.here[0].clone(), l.there[1].clone()];
    assert_eq!(l.take_off(&went), (1, 1));
    assert_eq!((l.here[0].folder, l.there[0].folder), (docs, app));
    assert_eq!(l.take_off(&went), (0, 0));
    let rest = [l.here[0].clone(), l.there[0].clone()];
    assert!(!l.is_empty());
    l.take_off(&rest);
    assert!(l.is_empty());
}

/// The other computer names what a pass moved, a folder that went as one and
/// a repository file by file.
#[test]
fn what_paths_bring_in_line_is_found_in_the_list() {
    let (app, docs) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let mut l = Listing::default();
    l.start(app, "app");
    for rel in ["a.rs", "old/deep/b.rs", "older.rs", "lib/.git"] {
        l.push(Side::Here, Edit::Changed, rel);
    }
    l.push(Side::There, Edit::Added, "c.rs");
    l.push_both("both.rs");
    l.start(docs, "docs");
    l.push(Side::Here, Edit::Changed, "a.rs");
    l.finish();
    let all = ["a.rs", "old", "lib/.git/refs/heads/main", "c.rs", "both.rs"];
    let paths: Vec<_> = all.iter().map(|rel| (app, rel.to_string())).collect();
    let found = l.among(&paths);
    assert!(found.iter().all(|f| f.folder == app), "{found:?}");
    let found: Vec<_> = found.iter().map(|f| f.rel.as_str()).collect();
    assert_eq!(found, ["a.rs", "lib/.git", "old/deep/b.rs", "c.rs"]);
}

#[test]
fn a_repository_that_is_gone_is_listed_as_removed() {
    let mut l = Listing::default();
    l.start(Uuid::from_u128(1), "app");
    let mut found = Paths {
        folder: "app".into(),
        listing: Some(l),
        ..Default::default()
    };
    let mut repo = found.for_repo();
    for rel in [".git/HEAD", ".git/index", "lib/.git/old"] {
        repo.note(Side::Here, Edit::Removed, rel);
    }
    found.repo(repo, |side, root| side == Side::Here && root == "lib/.git");
    let mut l = found.listing.unwrap();
    l.finish();
    let lines: Vec<_> = l.here.iter().map(|l| (l.rel.as_str(), l.edit)).collect();
    let left = ("lib/.git", Edit::Changed);
    assert_eq!(lines, [(".git", Edit::Removed), left]);
}

#[test]
fn a_list_ends_somewhere_and_says_so() {
    let mut l = Listing::default();
    l.start(Uuid::from_u128(1), "app");
    for n in 0..MOST {
        l.push(Side::Here, Edit::Added, &n.to_string());
    }
    assert!(!l.cut_here);
    l.push(Side::Here, Edit::Added, "one more");
    l.push(Side::There, Edit::Added, "theirs");
    l.finish();
    assert_eq!((l.here.len(), l.cut_here), (MOST, true));
    assert_eq!((l.there.len(), l.cut_there), (1, false));
    assert_eq!(l.place(Uuid::from_u128(1)), None, "the only folder");
}
