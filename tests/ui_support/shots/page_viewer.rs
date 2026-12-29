//! A file opened on a project's page, over the card that lists it.

use super::super::SIZE;
use super::home::listed;
use super::{FakeBackend, shot, shot_at};
use project_transfer::net::FilePart;
use project_transfer::transfer::check::Side;
use project_transfer::transfer::projects::now_ms;
use project_transfer::viewer::{FileAsk, FileView, Shown};
use std::path::Path;
use std::sync::Arc;

const HERE: &str = "//! Where each bed goes, and what stands beside it.

use crate::beds::{Bed, Neighbour};

/// Beds that get the morning sun come first, so that what is sown early has the best of the light.
pub fn order(beds: &mut [Bed]) {
    beds.sort_by_key(|b| (b.sun, b.row));
}

/// Whether two beds can share a hose.
pub fn share(a: &Bed, b: &Bed) -> bool {
    a.row.abs_diff(b.row) <= 1
}
";

fn there() -> String {
    HERE.replace("morning sun", "evening sun")
        .replace("(b.sun, b.row)", "(b.row, b.sun)")
}

/// Has the viewer over the page of the first project show `rel`, which is in
/// the card of what `by` changed, or both did: the copies there are.
pub fn over_the_page(fake: &FakeBackend, rel: &str, by: Option<Side>) {
    let part = |t: &str, ago_ms: i64| {
        Some(Ok(FilePart {
            size: t.len() as u64,
            mtime_ms: now_ms() - ago_ms,
            bytes: t.as_bytes().to_vec(),
        }))
    };
    fake.update(|s| {
        let p = &s.projects[0];
        let list = &s.changes.checked[&p.id].list;
        let both: Vec<_> = list.both.iter().map(|(l, _)| l.clone()).collect();
        let files = match by {
            Some(Side::Here) => &list.here,
            Some(Side::There) => &list.there,
            None => &both,
        };
        let l = files.iter().find(|l| l.rel == rel).expect("a listed file");
        let ask = FileAsk::listed(p, s.peers[0].peer.id, l, by).unwrap();
        let shown = Shown::build(
            part(HERE, 180_000).filter(|_| ask.copies.here()),
            part(&there(), 7_200_000).filter(|_| ask.copies.there()),
        );
        let opened = s.file_view.as_ref().map_or(1, |v| v.opened + 1);
        s.file_view = Some(FileView {
            ask,
            opened,
            shown: Some(Arc::new(shown)),
        });
    });
}

pub fn all(dir: &Path) {
    let view = |rel, by| {
        let fake = listed(20);
        over_the_page(&fake, rel, by);
        fake
    };
    let (here, there) = (Some(Side::Here), Some(Side::There));
    for (name, rel, by, size) in [
        ("47p-viewer-page", "src/beds/layout.rs", here, SIZE),
        ("47q-viewer-page-new", "src/beds/rotation.rs", here, SIZE),
        ("47r-viewer-page-removed", "docs/old-sketch.md", here, SIZE),
        ("47s-viewer-page-there", "README.md", there, SIZE),
        ("47t-viewer-page-both", "Cargo.toml", None, SIZE),
        (
            "47u-viewer-page-short",
            "src/beds/layout.rs",
            here,
            [600.0, 400.0],
        ),
        (
            "47v-viewer-page-shortest",
            "src/beds/layout.rs",
            here,
            [450.0, 300.0],
        ),
    ] {
        shot_at(dir, name, view(rel, by), size, |_| {});
    }
    // A long path, which the buttons beside it leave less room.
    let long = "assets/plans/a-long-folder-name-for-the-allotment/north-bed.svg";
    let f = view(long, there);
    shot(dir, "47w-viewer-page-long-name", f, |_| {});
}
