use super::*;
use crate::manifest::Change;
use crate::model::Folder;

fn file(rel: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::File {
            size: 1,
            mtime_ms: 0,
            exec: false,
        },
    }
}

#[test]
fn each_kind_of_change_reads_the_copies_it_is_about() {
    let push = Direction::Push;
    assert_eq!(
        Copies::of(&Change::Add(file("a")), push),
        Some(Copies::Here)
    );
    assert_eq!(
        Copies::of(&Change::Add(file("a")), Direction::Pull),
        Some(Copies::There)
    );
    let update = Change::Update {
        entry: file("a"),
        dest_newer: false,
    };
    assert_eq!(Copies::of(&update, push), Some(Copies::Both));
    assert_eq!(
        Copies::of(&Change::TimestampOnly(file("a")), push),
        Some(Copies::SameContent)
    );
    assert_eq!(
        Copies::of(&Change::RemoveFile("a".into()), push),
        Some(Copies::There)
    );
    assert_eq!(
        Copies::of(&Change::RemoveFile("a".into()), Direction::Pull),
        Some(Copies::Here)
    );
    let gone = Change::RemoveDir {
        rel: "d".into(),
        files: 1,
        ignored: 0,
    };
    assert_eq!(Copies::of(&gone, push), None);
    let dir = Entry {
        rel: "src".into(),
        kind: Kind::Dir,
    };
    assert_eq!(Copies::of(&Change::Add(dir), push), None);
    assert_eq!(
        Copies::of(&Change::Replace { entry: file("a") }, push),
        None
    );
    assert!(Copies::SameContent.here() && !Copies::SameContent.there());
    assert!(Copies::Both.here() && Copies::Both.there());
}

/// What the other computer added in a folder that this one never got.
#[test]
fn a_copy_that_only_the_other_computer_has_needs_no_folder_here() {
    let id = uuid::Uuid::from_u128;
    let folder = Folder {
        id: id(20),
        name: "app".into(),
        local_path: None,
    };
    let mut p = Project {
        id: id(10),
        name: "app".into(),
        primary: folder.id,
        folders: vec![folder],
        commands: vec![],
        last_transfer: None,
        description: Default::default(),
    };
    let without = Project {
        folders: vec![],
        ..p.clone()
    };
    let ask = |p: &Project, edit, by| {
        let l = Listed {
            folder: id(20),
            rel: "a.txt".into(),
            edit,
        };
        FileAsk::listed(p, id(2), &l, by).map(|a| a.copies)
    };
    let there = Some(Copies::There);
    for p in [&p, &without] {
        assert_eq!(ask(p, Edit::Added, Some(Side::There)), there);
        assert_eq!(ask(p, Edit::Removed, Some(Side::Here)), there);
        assert_eq!(ask(p, Edit::Changed, Some(Side::There)), None);
        assert_eq!(ask(p, Edit::Added, Some(Side::Here)), None);
    }
    p.folders[0].local_path = Some("/work/app".into());
    let both = ask(&p, Edit::Changed, Some(Side::There));
    assert_eq!(both, Some(Copies::Both));
}

#[test]
fn a_pull_reads_this_computers_copy_in_the_destination() {
    let id = uuid::Uuid::from_u128;
    let p = Preview {
        request: crate::transfer::TransferRequest {
            peer: id(2),
            project: id(10),
            direction: Direction::Pull,
            send_everything: false,
            only_chosen: false,
        },
        folders: vec![crate::transfer::FolderPreview {
            folder: id(20),
            name: "app".into(),
            source_path: "/remote/app".into(),
            dest_path: "/work/app".into(),
            dest_will_be_created: false,
            plan: Default::default(),
            skipped: vec![],
            left_in_place: vec![],
            replaced: vec![],
            leftovers: vec![],
            baseline: Default::default(),
            ..Default::default()
        }],
        left_out: vec![],
        warnings: vec![],
        link: None,
        description: false,
        description_left: false,
        sync: None,
        files_only: false,
        unseen: false,
        in_place: false,
    };
    let ask = FileAsk::new(&p, 0, "a.txt", Copies::Here);
    assert_eq!(ask.local_root, PathBuf::from("/work/app"));
    assert_eq!((ask.peer, ask.project, ask.folder), (id(2), id(10), id(20)));
}

#[test]
fn an_edit_on_one_side_says_which_copies_there_are() {
    let (here, there) = (Some(Side::Here), Some(Side::There));
    for (edit, by, copies) in [
        (Edit::Added, here, Copies::Here),
        (Edit::Changed, here, Copies::Both),
        (Edit::Removed, here, Copies::There),
        (Edit::Added, there, Copies::There),
        (Edit::Changed, there, Copies::Both),
        (Edit::Removed, there, Copies::Here),
        (Edit::Changed, None, Copies::Both),
    ] {
        assert_eq!(Copies::after(edit, by), copies, "{edit:?} by {by:?}");
    }
}

#[test]
fn what_one_side_changed_goes_to_the_other_and_what_both_did_nowhere() {
    let way = |by| Opener::Page(by).way();
    assert_eq!(way(Some(Side::Here)), Some(Direction::Push));
    assert_eq!(way(Some(Side::There)), Some(Direction::Pull));
    assert_eq!(way(None), None);
}

#[test]
fn a_file_in_a_folder_without_a_place_here_has_nothing_to_show() {
    let id = uuid::Uuid::from_u128;
    let mut p = Project {
        id: id(10),
        name: "garden".into(),
        folders: vec![Folder {
            id: id(20),
            name: "app".into(),
            local_path: Some("/work/app".into()),
        }],
        primary: id(20),
        commands: Vec::new(),
        last_transfer: None,
        description: Default::default(),
    };
    let l = Listed {
        folder: id(20),
        rel: "beds.md".into(),
        edit: Edit::Changed,
    };
    let by = Some(Side::There);
    let ask = FileAsk::listed(&p, id(2), &l, by).unwrap();
    assert_eq!(ask.local_root, PathBuf::from("/work/app"));
    assert_eq!((ask.copies, ask.opener), (Copies::Both, Opener::Page(by)));
    p.folders[0].local_path = None;
    assert_eq!(FileAsk::listed(&p, id(2), &l, by), None);
}
