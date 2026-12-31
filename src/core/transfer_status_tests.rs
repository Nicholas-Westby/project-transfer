use super::*;
use crate::transfer::inventory::{Differences, Paths};

fn printed(report: &Report) -> Vec<String> {
    let lines = report.lines("Desk", None).into_iter();
    lines.map(|l| l.text).collect()
}

/// "Push" alone says it only to one who knows whose push it would be.
#[test]
fn a_likely_direction_names_both_computers() {
    let said = |d| printed(&Report::Status(d));
    assert_eq!(said(None), ["No transfer needed."]);
    assert_eq!(
        said(Some(Direction::Push)),
        ["Transfer needed. Likely direction is push, from this computer to Desk."]
    );
    assert_eq!(
        said(Some(Direction::Pull)),
        ["Transfer needed. Likely direction is pull, from Desk to this computer."]
    );
}

#[test]
fn a_comparison_is_told_in_the_apps_own_words_one_path_to_a_line() {
    let paths = |count, listed: &[&str]| Paths {
        count,
        listed: listed.iter().map(|p| p.to_string()).collect(),
    };
    let report = Report::Compared(Differences {
        description: true,
        // A name another computer chose: a line end in it would start a
        // line that reads as the app's own.
        there: paths(1, &["src/a\nOnly on this computer (9)"]),
        here: paths(2002, &["src/b", "src/c"]),
        ..Default::default()
    });
    assert_eq!(
        printed(&report),
        [
            "The project descriptions differ.",
            "Only on this computer (2,002)",
            "  src/b",
            "  src/c",
            "Showing 2 of these 2,002 paths.",
            "Only on the other computer (1)",
            "  src/a\\u{a}Only on this computer (9)",
        ]
    );
    let same = Report::Compared(Differences::default());
    assert_eq!(printed(&same), ["The project files and description match."]);
}

#[test]
fn this_computers_own_user_is_told_which_file_a_scan_could_not_open() {
    use crate::manifest::Unopenable;
    let scan = anyhow::Error::new(Unopenable("src/trail.".into())).context(Unfit::Name);
    assert_eq!(
        unscanned(&scan),
        "A file in this computer's copy has a name that ends with a dot or a space, which \
         Windows programs can't open. Rename or remove it here, then try again. The file is \
         `src/trail.`."
    );
    let busy = anyhow::Error::new(Unfit::InUse);
    assert!(unscanned(&busy).ends_with("Close it here, then try again."));
    // Which file to close, as a transfer's own scan would say.
    let held = crate::transfer::inventory::Held("db/app\nsqlite".into());
    assert!(
        unscanned(&anyhow::Error::new(held).context(Unfit::InUse))
            .ends_with("Close it here, then try again. The file is `db/app\\u{a}sqlite`.")
    );
    assert_eq!(
        unscanned(&anyhow::anyhow!("/home/me/Dev is gone")),
        NOT_SCANNED
    );
    assert_eq!(
        NOT_SCANNED,
        "Could not read all of this computer's project folders: a folder may be missing, or a \
         file in one could not be read. The log says more (Settings, Open log folder)."
    );
}
