//! Transfers whose preview has lines ticked or unticked before it runs,
//! as the user does before confirming.

use super::Instance;
use project_transfer::model::{Direction, ProjectId};
use project_transfer::transfer::{self, Preview, Summary};
use tokio::sync::mpsc;

/// A push or pull from A to B whose preview `choose` changes first.
pub async fn transfer_with(
    a: &Instance,
    b: &Instance,
    project: ProjectId,
    direction: Direction,
    choose: impl FnOnce(&mut Preview),
) -> (Preview, Summary) {
    let mut conn = a.open(b).await;
    let req = a.request(b, project, direction).await;
    let mut preview = transfer::prepare(&mut conn, &a.shared, req).await.unwrap();
    choose(&mut preview);
    let (tx, _rx) = mpsc::unbounded_channel();
    let ran = transfer::execute(
        &mut conn,
        &a.shared,
        preview.clone(),
        tx,
        Default::default(),
    );
    (preview, ran.await.unwrap())
}

/// Ticks every line, the ones the preview unticked itself included.
pub fn tick_all(p: &mut Preview) {
    for f in &mut p.folders {
        f.unticked.clear();
    }
}

/// Unticks the line about `rel`, in the first folder.
pub fn untick(rel: &str) -> impl FnOnce(&mut Preview) {
    move |p| {
        p.folders[0].unticked.insert(rel.to_string());
    }
}
