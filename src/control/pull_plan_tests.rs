//! What a pull's plan holds of its preview, and what a finished pull
//! took of it.

use super::*;
use crate::manifest::{Entry, Plan};
use crate::model::Direction;
use crate::net::Place;
use crate::transfer::{Failure, Replaced, TransferRequest, whole};

fn file(rel: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::File {
            size: 1,
            mtime_ms: 1,
            exec: false,
        },
    }
}

fn folder(changes: Vec<Change>, unproven: &[&str]) -> FolderPreview {
    FolderPreview {
        name: "garden".into(),
        dest_path: "/home/sam/Dev/garden".into(),
        plan: Plan {
            changes,
            needs_hash: Vec::new(),
        },
        unproven: std::sync::Arc::new(unproven.iter().map(|r| r.to_string()).collect()),
        ..Default::default()
    }
}

fn pull(folders: Vec<FolderPreview>) -> Preview {
    Preview {
        request: TransferRequest {
            peer: uuid::Uuid::nil(),
            project: uuid::Uuid::nil(),
            direction: Direction::Pull,
            send_everything: false,
            only_chosen: false,
        },
        folders,
        left_out: Vec::new(),
        warnings: Vec::new(),
        link: None,
        description: false,
        description_left: false,
        sync: None,
        files_only: true,
        unseen: true,
        in_place: false,
    }
}

/// How a pull ended whose line at `rel` failed while this computer's
/// folder at its path was going.
fn failed(rel: &str) -> Summary {
    Summary {
        failures: vec![Failure {
            folder: "garden".into(),
            rel: rel.into(),
            why: "Could not write it: Permission denied".into(),
            place: Place::Here,
            part_gone: true,
        }],
        ..Default::default()
    }
}

/// On a disk that holds one name per spelling, the other computer's file
/// `Kit` is written over this one's folder `kit`. The line that fails is
/// the one that writes, under the other computer's name.
#[test]
fn a_folder_that_goes_for_a_name_of_another_case_is_found_by_the_line_that_writes() {
    let mut f = folder(vec![Change::Add(file("Kit"))], &["Kit"]);
    f.replaced = vec![Replaced {
        rel: "kit".into(),
        files: 2,
        ignored: 0,
        by: "a file".into(),
        was_folder: true,
    }];
    let mut p = pull(vec![f]);
    let only_here = whole(&mut p);
    let plan = Planned::of(&p, only_here, true);
    let kit = Gone {
        folder: "garden".into(),
        rel: "kit".into(),
        is_dir: true,
        holding: " (2 files)".into(),
        line: "Kit".into(),
    };
    assert_eq!(plan.replaces, [(kit.clone(), "a file".to_string())]);

    let named = |all: &[(&Gone, Option<&str>)]| -> Vec<String> {
        all.iter().map(|(g, _)| g.named()).collect()
    };
    let none = Summary::default();
    let took = plan.took(&none);
    assert_eq!(named(&took.removed), ["garden/kit/ (2 files)"]);
    assert!(took.in_part.is_empty());
    assert_eq!(took.only_here.len(), 1);
    assert_eq!(
        (took.only_here[0].rel.as_str(), took.only_here[0].in_part),
        ("kit", false)
    );

    // The folder could not go whole for the file: it is not removed, and
    // may be gone in part.
    let s = failed("Kit");
    let took = plan.took(&s);
    assert!(took.removed.is_empty(), "{:?}", named(&took.removed));
    assert_eq!(named(&took.in_part), ["garden/kit/ (2 files)"]);
    assert_eq!(
        (took.only_here[0].rel.as_str(), took.only_here[0].in_part),
        ("kit", true)
    );
    // Nothing failed under the folder's own name.
    let s = failed("kit");
    let took = plan.took(&s);
    assert_eq!(named(&took.removed), ["garden/kit/ (2 files)"]);
}

#[test]
fn a_folder_that_is_made_differs_and_a_project_that_was_not_here_is_new() {
    let mut p = pull(vec![folder(Vec::new(), &[])]);
    let plan = Planned::of(&p, Vec::new(), true);
    assert_eq!((plan.differs, plan.new_project), (false, false));
    assert!(Planned::of(&p, Vec::new(), false).new_project);
    // The folder isn't on this computer's disk yet: the pull makes it.
    p.folders[0].dest_will_be_created = true;
    assert!(Planned::of(&p, Vec::new(), true).differs);
    // One matched by its name with a project here is that project.
    p.link = Some(crate::transfer::link::Link {
        from: uuid::Uuid::from_u128(1),
        to: uuid::Uuid::nil(),
        folders: Default::default(),
        their_name: "Garden".into(),
    });
    let plan = Planned::of(&p, Vec::new(), false);
    assert_eq!((plan.matched, plan.new_project), (true, false));
}
