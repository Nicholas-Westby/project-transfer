//! The look a pass of a continuous push or pull begins with: whether the
//! other computer lets it, what both copies hold, and what goes by that.

use super::may;
use super::{Cannot, Kept, OfPass, Order, Reached, There};
use crate::model::FolderId;
use crate::net::{Connection, Shared, lost};
use crate::transfer::changed::Paths;
use crate::transfer::listed::Listing;
use crate::transfer::look::{For, Looked, look};
use crate::transfer::prepare::{check_peer, prepare_with};
use crate::transfer::recorded::{Held, record_held};
use crate::transfer::seen::Seen;
use crate::transfer::{AsScanned, FolderPreview, Preview, TransferRequest, theirs};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// How long the other computer has to answer the first request. The
/// connection stood idle since the last pass, and a network can drop one
/// without a word.
const ANSWERS_WITHIN: Duration = Duration::from_secs(20);

/// What a look came to: what goes, if anything does, and what is said of the
/// rest.
pub(super) struct Looks {
    pub(super) looked: Looked,
    pub(super) preview: Option<Preview>,
    pub(super) scanned: HashMap<FolderId, Arc<AsScanned>>,
    /// What both hold, for the record of what goes.
    pub(super) held: Held,
    pub(super) covered: may::Covered,
    pub(super) there: Option<There>,
}

pub(super) async fn looks(
    conn: &mut Connection,
    shared: &Shared,
    order: &Order,
    kept: &mut Kept,
    told: &impl Fn(Reached),
) -> anyhow::Result<Looks> {
    let req = TransferRequest {
        peer: order.peer,
        project: order.project,
        direction: order.direction,
        send_everything: false,
        only_chosen: true,
    };
    check_peer(conn, &req)?;
    let status = tokio::time::timeout(ANSWERS_WITHIN, theirs::status(conn)).await;
    let status = status.unwrap_or_else(|_| {
        let name = conn.peer_name();
        Err(lost(anyhow::anyhow!("{name} doesn't answer any more.")))
    })?;
    may::allowed(conn.peer_name(), shared, order, &status).await?;
    told(Reached::Looking);
    let knows = status.continuous;
    // Asked before the look, so that whatever changes there after it counts.
    let mut there = None;
    if knows && order.told {
        there = Some(may::announce(conn, shared, order, told).await?);
    }

    // Out of `kept` for as long as the look also reads that.
    let mut known = std::mem::take(&mut kept.known);
    let what = For {
        known: Some(&mut known),
        list: Some(Paths {
            listing: Some(Listing::default()),
            ..Default::default()
        }),
        pass: Some(OfPass {
            kept,
            direction: order.direction,
            id: knows.then_some(order.id),
            spare: &order.spare,
            reads: order.reads,
        }),
    };
    let looked = look(conn, shared, &req, &status.projects, what).await;
    kept.known = known;
    let mut looked = looked?;
    let covered = may::covered(order, conn.peer_name(), &looked)?;
    // One that can't start is none that the other computer's user has to
    // hear of.
    if knows && !order.told {
        there = Some(may::announce(conn, shared, order, told).await?);
    }

    let mut scans = std::mem::take(&mut looked.scans);
    let mut scanned = HashMap::new();
    let mut held = Held::default();
    let mut differs = false;
    if let Some(record) = &mut scans.pass {
        kept.learned(record);
        if let Some(news) = record.news() {
            record_held(shared, order.project, order.peer, news).await;
        }
        scanned = std::mem::take(&mut record.scanned);
        differs = record.differs;
        if differs {
            held = record.held();
        }
    }
    let mut preview = None;
    if differs {
        let ready = prepare_with(conn, shared, req, scans, true, |_| {}, async {}).await?;
        preview = Some(ticked(ready, &covered.folders)?);
    }
    Ok(Looks {
        looked,
        preview,
        scanned,
        held,
        covered,
        there,
    })
}

/// `p` with what goes ticked, and nothing of the folders that are left out.
fn ticked(mut p: Preview, covered: &[FolderId]) -> anyhow::Result<Preview> {
    if p.link.is_some() {
        // The two would only take each other's id by running it.
        return Err(Cannot("Transfer the project once first.".into()).into());
    }
    let there = |f: &FolderPreview| f.dest_set_up && !f.unclaimed;
    p.folders
        .retain(|f| there(f) && covered.contains(&f.folder));
    p.in_place = true;
    let own = Seen {
        cut: true,
        ..Default::default()
    };
    own.tick(&mut p);
    Ok(p)
}
