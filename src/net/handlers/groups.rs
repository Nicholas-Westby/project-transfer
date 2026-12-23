//! Tells a paired computer how the commands here are arranged, for a
//! program there to propose edits of it: as little as `proposals::layout`
//! says. The gate has checked the pairing for this request, and whether
//! this computer's user takes proposals is read for each one.

use super::Ctx;
use crate::model::TakeProposals;
use crate::proposals::{Between, Held, Layouts, both_have, layouts, off};
use crate::protocol::Response;
use tracing::info;

pub(super) async fn told(ctx: &Ctx<'_>, held: &[Held]) -> Response {
    let settings = ctx.shared.settings.read().await.clone();
    let name = &ctx.peer.name;
    if settings.proposals == TakeProposals::Off {
        info!("did not tell {name} the command groups: proposals are off");
        return Response::CommandGroups(Layouts::Off {
            reason: off(&settings.name, "ask again"),
        });
    }
    let projects = ctx.shared.projects.read().await;
    let between = Between {
        asker: &ctx.peer.fingerprint,
        asked: &ctx.shared.identity.fingerprint(),
    };
    let both = both_have(&projects, held, between);
    let told = layouts(&projects, &settings.command_order, &both);
    info!("told {name} the command groups of {} projects", told.len());
    Response::CommandGroups(Layouts::Of(told))
}
