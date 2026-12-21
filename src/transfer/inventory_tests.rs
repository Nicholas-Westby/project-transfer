use super::*;

#[test]
fn counts_all_differences_and_keeps_the_displayed_folder_names() {
    let mut here = Inventory::new("one");
    let mut there = Inventory::new("two");
    let a = here.folder("Source").unwrap();
    let b = there.folder("SOURCE").unwrap();
    a.add("file".into(), "first".into());
    b.add("file".into(), "second".into());
    for i in 0..250 {
        b.add(format!("file-{i:03}"), "other".into());
    }
    here.folder("Empty").unwrap();
    assert!(there.folder("source").is_err());
    let report = there.compare(Some(&here));
    assert!(report.description);
    assert_eq!(report.here.listed, ["Empty/"]);
    assert_eq!(report.different.listed, ["Source/file"]);
    assert_eq!(report.there.count, 250);
    assert_eq!(report.there.listed.len(), 200);
    assert_eq!(report.there.listed[199], "SOURCE/file-199");
}

#[test]
fn a_path_is_counted_as_long_as_json_writes_it() {
    let mut every: String = (0..0x80u8).map(char::from).collect();
    every.push_str("é ❤️ \u{202e}");
    for text in [every.as_str(), "", "plain/name.txt", "\u{1}\u{1}\u{1}"] {
        let written = serde_json::to_string(text).unwrap();
        assert_eq!(json_len(text), written.len() - 2, "{text:?}");
    }
    assert_eq!(json_len("\u{1}\u{1}\u{1}"), 18);
}

#[test]
fn what_keeps_a_copy_from_being_compared_says_whose_copy_and_no_path() {
    assert_eq!(
        Unfit::TooManyPaths.said(true),
        "This computer's copy has too many paths to compare. Narrow the project with \
         ignore rules here, then compare again."
    );
    assert_eq!(
        Unfit::FolderNames.said(false),
        "The other computer's copy has two folders whose names read the same. Give them \
         distinct names there, then compare again."
    );
    assert_eq!(
        Unfit::RulesChanged.said(false),
        "The other computer's ignore rules changed during the comparison. Compare again."
    );
    let mut one = Inventory::new("");
    one.folder("Source").unwrap();
    assert_eq!(
        one.folder("source \u{200b}").unwrap_err(),
        Unfit::FolderNames
    );
    assert_eq!(one.folder("\u{200b}").unwrap_err(), Unfit::FolderNames);
}

#[test]
fn a_file_another_program_holds_is_a_reason_that_names_no_file() {
    use std::io::{Error, ErrorKind};
    let held = |e: Error, windows| Unfit::held(e, windows, "db/app.sqlite");
    let reason = |e: Error, windows| held(e, windows).downcast_ref::<Unfit>().copied();
    // Windows' sharing and lock violations, by their numbers.
    for code in [32, 33] {
        assert_eq!(
            reason(Error::from_raw_os_error(code), true),
            Some(Unfit::InUse)
        );
    }
    assert_eq!(
        reason(ErrorKind::ResourceBusy.into(), false),
        Some(Unfit::InUse)
    );
    // Elsewhere 33 is a number out of range, and a file that is gone
    // is no file in use on any system.
    assert_eq!(reason(Error::from_raw_os_error(33), false), None);
    assert_eq!(reason(ErrorKind::NotFound.into(), true), None);
    assert_eq!(
        Unfit::InUse.said(true),
        "A file in this computer's copy is open in another program, which keeps it from \
         being read. Close it here, then try again."
    );
    assert_eq!(
        Unfit::InUse.said(false),
        "A file in the other computer's copy is open in another program, which keeps it \
         from being read. Close it there, then try again."
    );
    // The file is kept under the reason, for its own computer alone, and
    // under a reason of the system's, which no other computer is told.
    let busy = held(Error::from_raw_os_error(32), true);
    assert_eq!(busy.downcast_ref::<Held>().unwrap().0, "db/app.sqlite");
    let denied = held(ErrorKind::PermissionDenied.into(), true);
    assert!(denied.downcast_ref::<Held>().is_none());
    assert!(format!("{denied:#}").starts_with("could not read `db/app.sqlite`: "));
    // The scan names the file where it is; the reason for both
    // computers doesn't.
    let scan = anyhow::Error::new(crate::manifest::Unopenable("src/trail.".into()));
    let told = Unfit::named(scan);
    assert_eq!(told.downcast_ref::<Unfit>(), Some(&Unfit::Name));
    assert!(told.downcast_ref::<crate::manifest::Unopenable>().is_some());
    assert_eq!(
        Unfit::Name.said(false),
        "A file in the other computer's copy has a name that ends with a dot or a space, \
         which Windows programs can't open. Rename or remove it there, then try again."
    );
    let other = Unfit::named(anyhow::anyhow!("no such folder"));
    assert!(other.downcast_ref::<Unfit>().is_none());
}
