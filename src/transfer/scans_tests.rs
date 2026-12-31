use super::*;
use crate::manifest::{Entry, Reads, compare};
use crate::net::test_support::answering;
use crate::recovery::History;
use std::path::Path;

fn script(exec: bool) -> Manifest {
    let kind = Kind::File {
        size: 4,
        mtime_ms: 7,
        exec,
    };
    Manifest {
        entries: vec![Entry {
            rel: "install".into(),
            kind,
        }],
        ..Default::default()
    }
}

#[test]
fn a_script_is_unchanged_next_to_a_copy_on_windows() {
    let (mut mac, mut pc) = (script(true), script(false));
    exec_between(&mut mac, &mut pc, [Os::MacOs; 2]);
    assert_eq!(compare(&mac, &pc).changes.len(), 1, "two Macs keep the bit");
    exec_between(&mut mac, &mut pc, [Os::MacOs, Os::Windows]);
    assert!(compare(&mac, &pc).changes.is_empty());
}

/// Whichever computer has it. What goes from there then has the bit of the
/// other copy.
#[test]
fn a_script_is_unchanged_next_to_a_copy_on_a_disk_without_the_bit() {
    for swapped in [false, true] {
        let (mut mac, mut stick) = (script(true), script(false));
        stick.no_exec = true;
        let mut both = [&mut mac, &mut stick];
        if swapped {
            both.reverse();
        }
        let [a, b] = both;
        // A preview after a look goes through it again.
        exec_between(a, b, [Os::MacOs, Os::Linux]);
        exec_between(a, b, [Os::MacOs, Os::Linux]);
        assert!(compare(&mac, &stick).changes.is_empty());
        assert_eq!(stick.entries, script(true).entries);
    }
}

/// Studio, whose version reads the rules it gets letter by letter and says
/// nothing of `by_look`. Its copy is at `root`.
fn older(root: PathBuf) -> Connection {
    answering(move |asked| {
        let Request::Manifest { mut ignore, .. } = asked else {
            panic!("asked for {asked:?}");
        };
        ignore.by_look = false;
        let matcher = Matcher::new(&ignore).unwrap();
        let scan = Response::Manifest(Box::new(FolderScan {
            manifest: ignored::scan(&root, &matcher, false, Reads::Files).unwrap(),
            path: "there".into(),
            exists: true,
            set_up: true,
            os: Os::current(),
            baseline: None,
            baseline_at: None,
        }));
        (serde_json::to_value(scan).unwrap(), Vec::new())
    })
}

fn ctx<'a>(conn: &'a mut Connection, spec: IgnoreSpec, history: &'a History) -> Ctx<'a> {
    Ctx {
        conn,
        matcher: Matcher::new(&spec).unwrap(),
        spec,
        history,
        project: uuid::Uuid::nil(),
        warnings: Vec::new(),
        left_out: Vec::new(),
        scans: Scans::default(),
        want_baseline: false,
        check: false,
    }
}

fn app() -> Ask<'static> {
    Ask {
        folder: uuid::Uuid::nil(),
        folder_name: "app",
        project_name: "Garden",
        multi: false,
        hint: None,
    }
}

/// What `spec` leaves of the copies `here` and `there`, of which an older
/// version has the second one.
async fn left_of(spec: IgnoreSpec, here: &Path, there: &Path) -> [Manifest; 2] {
    let home = tempfile::tempdir().unwrap();
    let (mut conn, history) = (older(there.into()), History::new(home.path()));
    let mut ctx = ctx(&mut conn, spec, &history);
    let theirs = ctx.remote_scan(app()).await.unwrap().manifest;
    let mine = ctx.local_scan(here.into(), Os::current(), None).await;
    [mine.unwrap(), theirs]
}

/// What a pull goes by is the scan here.
#[tokio::test]
async fn the_other_computer_keeps_its_scan_for_a_push_alone() {
    let home = tempfile::tempdir().unwrap();
    let history = History::new(home.path());
    for (goes, kept) in [
        (None, false),
        (Some(Direction::Push), true),
        (Some(Direction::Pull), false),
    ] {
        let (tell, asked) = std::sync::mpsc::channel();
        let mut conn = answering(move |request| {
            let Request::Manifest { bound, .. } = request else {
                panic!("asked for {request:?}");
            };
            tell.send(bound).unwrap();
            let reason = "not now".into();
            let no = Response::Refused { reason };
            (serde_json::to_value(no).unwrap(), Vec::new())
        });
        let mut ctx = ctx(&mut conn, IgnoreSpec::default(), &history);
        ctx.scans.bound = goes;
        assert!(ctx.remote_scan(app()).await.is_err());
        assert_eq!(asked.recv(), Ok(kept), "{goes:?}");
    }
}

/// The two may store one folder's name with its accents in other ways. If
/// one alone left it out it would look new or deleted, and go.
#[tokio::test]
async fn an_ignored_folder_is_no_change_next_to_an_older_version() {
    let spellings = ["\u{e9}t\u{e9}", "e\u{301}te\u{301}"];
    for (rule, here, there) in (0..8).map(|n| {
        let of = |bit: usize| spellings[n >> bit & 1];
        (of(0), of(1), of(2))
    }) {
        let copies = [here, there].map(|name| {
            let root = tempfile::tempdir().unwrap();
            std::fs::create_dir(root.path().join(name)).unwrap();
            for file in [format!("{name}/plan.txt"), format!("{name}.txt")] {
                std::fs::write(root.path().join(file), "p").unwrap();
            }
            std::fs::write(root.path().join(format!("{name}.map")), "m").unwrap();
            root
        });
        let spec = IgnoreSpec {
            patterns: vec![format!("{rule}/"), format!("{rule}.*")],
            always_include: vec![format!("{rule}.map")],
            by_look: true,
            ..Default::default()
        };
        let [mine, theirs] = left_of(spec, copies[0].path(), copies[1].path()).await;
        for (m, name) in [(mine, here), (theirs, there)] {
            let rels: Vec<&str> = m.entries.iter().map(|e| e.rel.as_str()).collect();
            let case = format!("{rule:?} for {here:?} and {there:?}");
            assert_eq!(rels, [format!("{name}.map")], "{case}");
            assert_eq!(m.ignored_dirs, [name], "{case}");
            assert_eq!(m.ignored_in_dir[""], 1, "{case}");
        }
    }
}
