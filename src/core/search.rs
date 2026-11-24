//! Looking for the computer this one runs on, for when it runs in a container
//! or a virtual machine behind NAT, where mDNS doesn't reach: tries where such
//! a host usually is (`hosts`), lists what answers, and keeps connections
//! parked there so the host can call back (`net::park`).

use super::sightings::Source;
use super::{Core, HostSearch};
use crate::address::{DEFAULT_PORT, own_ips};
use crate::hosts::{NAMES, Watch, targets};
use crate::model::InstanceId;
use crate::net::{Connection, Parker, Shared};
use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::sync::Notify;
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout};
use tracing::{debug, trace, warn};

/// While the Computers dialog is open, until a host answers, and while the
/// connections parked on one keep failing.
const OFTEN: Duration = Duration::from_secs(4);
/// Otherwise: the connections parked on the host show it is there.
const SELDOM: Duration = Duration::from_secs(60);
/// A host is on the same computer or one hop away.
const PROBE_WAIT: Duration = Duration::from_secs(3);
/// Looking a name up can go out to DNS, so it is done rarely.
const NAMES_EVERY: Duration = Duration::from_secs(300);
const LOOKUP_WAIT: Duration = Duration::from_secs(2);

/// Who answered at an address, or why nothing did.
type Answer = Result<(InstanceId, String), String>;

impl Core {
    pub(super) async fn search(self, how: HostSearch) {
        let me = self.shared.settings.read().await.id;
        let trouble = Arc::new(Notify::new());
        let mut watch = Watch::default();
        let mut parkers: HashMap<InstanceId, (SocketAddr, Parker)> = HashMap::new();
        let mut names = Names::default();
        // Addresses that never answered, logged once; and this computer's.
        let (mut quiet, mut selves) = (HashSet::new(), HashSet::new());
        let mut forget_selves = Instant::now() + NAMES_EVERY;
        loop {
            let started = Instant::now();
            // A network change can put another computer at one of them.
            if started >= forget_selves {
                selves.clear();
                forget_selves = started + NAMES_EVERY;
            }
            let (mut places, pace) = match &how {
                HostSearch::Off => return,
                HostSearch::Usual => (names.targets().await, None),
                HostSearch::At(list, every) => (list.clone(), Some(*every)),
            };
            places.retain(|a| !selves.contains(a));
            let mut answers = Vec::new();
            for (addr, answer) in probe_all(&self.shared, &places).await {
                let answer = match answer {
                    Ok((id, _)) if id == me => {
                        debug!("{addr} is this computer, so it isn't tried again");
                        selves.insert(addr);
                        continue;
                    }
                    Ok(seen) => Some(seen),
                    Err(why) => {
                        let known = watch.hosts().any(|h| h.addrs.contains(&addr));
                        if known || quiet.insert(addr) {
                            debug!("nothing answered at {addr}: {why}");
                        } else {
                            trace!("nothing answered at {addr}: {why}");
                        }
                        None
                    }
                };
                answers.push((addr, answer));
            }
            for ev in watch.round(&answers) {
                let _ = self.sightings.send((Source::Probe, ev));
            }
            self.keep_parked(&watch, &mut parkers, &trouble);
            let failing = parkers.values().any(|(_, p)| p.parked() == 0);
            let often = self.looking.load(Ordering::Relaxed) || watch.is_empty() || failing;
            let every = pace.unwrap_or(if often { OFTEN } else { SELDOM });
            tokio::select! {
                _ = tokio::time::sleep_until(started + every) => {}
                _ = self.look_now.notified() => {}
                // Hurries the next round only up to the usual pace: rounds
                // one right after another would lose a host that restarts.
                _ = trouble.notified() => tokio::select! {
                    _ = tokio::time::sleep_until(started + every.min(OFTEN)) => {}
                    _ = self.look_now.notified() => {}
                },
            }
        }
    }

    /// One parker per host, at the first address it answers at; a host
    /// that answers at two would otherwise push its own out.
    fn keep_parked(
        &self,
        watch: &Watch,
        parkers: &mut HashMap<InstanceId, (SocketAddr, Parker)>,
        trouble: &Arc<Notify>,
    ) {
        parkers
            .retain(|id, (addr, _)| watch.hosts().any(|h| h.id == *id && h.addrs.contains(addr)));
        for host in watch.hosts() {
            let Some(&addr) = host.addrs.first() else {
                continue;
            };
            if parkers.contains_key(&host.id) {
                continue;
            }
            match Parker::start(&self.shared, addr, host.id, trouble.clone()) {
                Ok(p) => {
                    debug!("parking connections on {} at {addr}", host.name);
                    parkers.insert(host.id, (addr, p));
                }
                Err(e) => warn!("could not park connections on {}: {e:#}", host.name),
            }
        }
    }
}

/// Tries every address at once, each for at most PROBE_WAIT.
async fn probe_all(shared: &Shared, places: &[SocketAddr]) -> Vec<(SocketAddr, Answer)> {
    let mut set = JoinSet::new();
    for &addr in places {
        let shared = shared.clone();
        set.spawn(async move {
            let answer = match timeout(PROBE_WAIT, Connection::open(addr, &shared)).await {
                Ok(Ok(mut conn)) => {
                    conn.close().await;
                    Ok((conn.peer_id(), conn.peer_name().to_string()))
                }
                Ok(Err(e)) => Err(format!("{e:#}")),
                Err(_) => Err("no answer within 3 seconds".to_string()),
            };
            (addr, answer)
        });
    }
    let mut answers = Vec::new();
    while let Some(done) = set.join_next().await {
        answers.extend(done.ok());
    }
    answers
}

/// The host names' addresses, looked up again every NAMES_EVERY.
#[derive(Default)]
struct Names {
    ips: Vec<IpAddr>,
    looked: Option<Instant>,
}

impl Names {
    async fn targets(&mut self) -> Vec<SocketAddr> {
        if self.looked.is_none_or(|t| t.elapsed() >= NAMES_EVERY) {
            self.ips = look_up().await;
            self.looked = Some(Instant::now());
        }
        let gateway = crate::gateway::default_v4();
        targets(&self.ips, gateway, &own_ips())
    }
}

async fn look_up() -> Vec<IpAddr> {
    let mut set = JoinSet::new();
    for name in NAMES {
        set.spawn(async move {
            let found = timeout(LOOKUP_WAIT, tokio::net::lookup_host((name, DEFAULT_PORT))).await;
            match found {
                Ok(Ok(addrs)) => addrs.map(|a| a.ip()).collect(),
                _ => Vec::new(),
            }
        });
    }
    let mut ips = Vec::new();
    while let Some(done) = set.join_next().await {
        ips.extend(done.unwrap_or_default());
    }
    ips
}
