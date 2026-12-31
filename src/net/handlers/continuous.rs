//! `Continuous`: another computer's continuous push to this one, or pull
//! from it, is on. The request is held, and what the other computer may do
//! here is looked at again whenever that changes and before each answer. A
//! pull hears by it that files changed and nothing else: not which, how many
//! or where.

use super::{Ctx, GrantUse, refused};
use crate::file_watch::{FileWatch, Place};
use crate::ignore_rules::{IgnoreSpec, Matcher};
use crate::model::{Direction, ProjectId};
use crate::net::continuous::{Holding, Not, OnHere, Over, Seen};
use crate::net::handlers::SessionState;
use crate::net::{gate, offer, stored_peer};
use crate::protocol::{Request, Response};
use crate::remote_commands::{PULL_FILES, PUSH_FILES};
use std::path::PathBuf;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::time::{Duration, Instant, sleep_until};
use uuid::Uuid;

/// The longest a request is held.
const LONGEST: u32 = 25;
/// How often what is allowed is looked at although nothing said that it
/// changed.
const AGAIN: Duration = Duration::from_secs(5);
/// How many bytes the patterns of an ignore list may have, which are made
/// ready to be matched here.
const LIST: usize = 1 << 20;

/// Fails once the other computer is gone, whose answer nobody would read.
pub(super) async fn hold(
    ctx: &Ctx<'_>,
    stream: &mut (impl AsyncRead + Unpin),
    req: &Request,
) -> anyhow::Result<Response> {
    let mut gone = [0; 1];
    tokio::select! {
        answer = answer(ctx, req) => Ok(answer),
        _ = stream.read(&mut gone) => {
            anyhow::bail!("{} left its continuous push or pull", ctx.peer.name)
        }
    }
}

async fn answer(ctx: &Ctx<'_>, req: &Request) -> Response {
    let Request::Continuous {
        id,
        project,
        direction,
        seen,
        ignore,
        wait,
    } = req
    else {
        return refused("Unexpected request.");
    };
    let what = OnHere {
        id: *id,
        peer: ctx.peer.id,
        project: *project,
        direction: *direction,
    };
    let on = &ctx.shared.continuous;
    let events = &ctx.shared.events;
    // Before it begins: what isn't allowed never shows here.
    if let Err(why) = allowed(ctx, req, *project).await {
        on.end(&what, Over::Refused, events);
        return refused(why);
    }
    let holding = match on.hold(what, events) {
        Ok(h) => h,
        Err(not) => return no(not),
    };
    if holding.first {
        let (kind, began) = (kind(*direction), Some(std::time::Instant::now()));
        let used = GrantUse::of(ctx, &SessionState::default(), *project, kind, began).await;
        holding.by(used);
    }
    let until = Instant::now() + Duration::from_secs((*wait).min(LONGEST).into());
    let rules = ignore.clone().unwrap_or_default();
    loop {
        let changed = holding.changed().notified();
        tokio::pin!(changed);
        changed.as_mut().enable();
        // First: one that isn't paired any more has none on here either, and
        // would only hear that it is over.
        let places = match allowed(ctx, req, *project).await {
            Ok(places) => places,
            Err(why) => {
                on.end(&what, Over::Refused, events);
                return refused(why);
            }
        };
        if let Err(not) = holding.still() {
            return no(not);
        }
        let mut files = match direction {
            Direction::Push => None,
            Direction::Pull => match watching(&holding, places, &rules).await {
                Ok(seen) => Some(seen),
                Err(not) => return no(not),
            },
        };
        let now = files.as_ref().map_or(0, |f| f.count());
        if now != *seen || Instant::now() >= until {
            return Response::Continuous {
                seen: now,
                stopped: false,
                closing: false,
                slow: files.is_some_and(|f| f.slow()),
            };
        }
        let next = files.as_ref().and_then(|f| f.until).map(Instant::from);
        let next = next.unwrap_or(until).min(Instant::now() + AGAIN);
        tokio::select! {
            () = changed => {}
            () = sleep_until(until.min(next)) => {}
            // A watch that is gone says so at once, each time. Of files that
            // begin to change the other computer hears once they are left
            // alone.
            Some(Ok(())) = async {
                match &mut files {
                    Some(f) => Some(f.heard.changed().await),
                    None => None,
                }
            } => {}
        }
    }
}

pub(super) fn ended(ctx: &Ctx<'_>, id: Uuid) -> Response {
    let on = &ctx.shared.continuous;
    // Only its own: the id alone says whose it is to nobody else.
    on.over(ctx.peer.id, id, &ctx.shared.events);
    Response::Ok
}

/// The command by which a computer may do it that has no permission for
/// all projects.
fn kind(way: Direction) -> &'static str {
    match way {
        Direction::Push => PUSH_FILES,
        Direction::Pull => PULL_FILES,
    }
}

fn no(why: Not) -> Response {
    let (stopped, closing) = match why {
        Not::No(why) => return refused(why),
        Not::Because(why) => return refused(why),
        Not::Stopped => (true, false),
        Not::Closing => (false, true),
    };
    Response::Continuous {
        seen: 0,
        stopped,
        closing,
        slow: false,
    }
}

/// The folders of the project here, or why the other computer may not do
/// this, looked up anew.
async fn allowed(ctx: &Ctx<'_>, req: &Request, project: ProjectId) -> Result<Vec<PathBuf>, String> {
    let me = ctx.shared.settings.read().await.name.clone();
    let peer = stored_peer(ctx.shared, ctx.peer.id, &ctx.peer.fingerprint).await;
    if let Err(refusal) = gate::check(req, peer.as_ref(), &me) {
        // An approval on this connection would be for one transfer.
        let nothing = SessionState::default();
        if !offer::covers(ctx.shared, &nothing, req, peer.as_ref()).await {
            return Err(refusal.theirs);
        }
    }
    let places: Vec<PathBuf> = {
        let projects = ctx.shared.projects.read().await;
        let Some(p) = projects.iter().find(|p| p.id == project) else {
            return Err(format!("{me} doesn't have this project any more."));
        };
        let places = p.folders.iter().filter_map(|f| f.local_path.clone());
        places.collect()
    };
    // A network drive that is off takes long to say so, and whoever wants to
    // change the projects would wait for it.
    let (history, all) = (ctx.shared.store.recovery.clone(), places.clone());
    let check = move || all.iter().try_for_each(|root| history.check_root(root));
    let checked = tokio::task::spawn_blocking(check).await;
    checked
        .unwrap_or_else(|e| Err(e.into()))
        .map_err(|e| e.to_string())?;
    Ok(places)
}

fn long(list: &IgnoreSpec) -> usize {
    let conditional = list.conditional.iter();
    let conditional = conditional.flat_map(|c| [&c.pattern, &c.alongside]);
    let all = list.patterns.iter().chain(&list.always_include);
    all.chain(conditional).map(String::len).sum()
}

/// The files of the project, watched for it by the other computer's rules.
/// Each new list has all of the project read, so for a moment it can be by
/// the ones before.
async fn watching(
    holding: &Holding,
    places: Vec<PathBuf>,
    ignore: &IgnoreSpec,
) -> Result<Seen, Not> {
    if long(ignore) > LIST {
        return Err(Not::No(
            "The ignore list is too long. Take patterns out of it, then try again.",
        ));
    }
    let watched = holding.watched(&places, ignore)?;
    if let Some(seen) = watched.filter(|seen| !seen.is_due()) {
        return Ok(seen);
    }
    let spec = ignore.clone();
    let rules = tokio::task::spawn_blocking(move || Matcher::new(&spec)).await;
    let rules = rules
        .map_err(anyhow::Error::from)
        .flatten()
        .map_err(|e| Not::Because(format!("The ignore list is not valid: {e:#}")))?;
    let timing = holding.timing();
    let place = |root: &PathBuf| Place {
        root: root.clone(),
        rules: rules.clone(),
    };
    let all = places.iter().map(place).collect();
    holding.watch(places, ignore, || FileWatch::start(all, timing))
}
