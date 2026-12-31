//! What this computer's server reports that isn't pairing: files
//! received or sent, projects changed, computers turned away, commands
//! asked for.

use super::Core;
use crate::net::NetEvent;

impl Core {
    pub(super) async fn other_net_event(&self, ev: NetEvent) {
        match ev {
            NetEvent::Refused { peer_name, reason } => {
                self.ui.warn(format!("Turned away {peer_name}: {reason}"));
            }
            NetEvent::UsedGrant {
                project,
                command,
                peer,
                outcome,
                took,
            } => {
                let source = format!("Requested by {}", self.peer_name(peer));
                let mut run =
                    super::PastRun::new(project, crate::model::groups::Row::Here(command), source);
                run.outcome = outcome;
                run.clock.end(took);
                // Said once it is over, and listed by when it began.
                let took = took.unwrap_or_default().as_millis();
                run.at_ms = run.at_ms.saturating_sub(took.try_into().unwrap_or(0));
                self.ui.update(|s| s.history.start(run));
            }
            NetEvent::Received {
                project,
                peer,
                files,
                folders,
                removed,
                kept,
                failed,
                pass,
            } => {
                if let Some(pass) = pass {
                    let counts = [files, removed, kept, failed];
                    return self.pass_arrived(pass, project, counts).await;
                }
                self.sync_projects().await;
                self.check_soon(project);
                let (what, who) = {
                    let s = self.ui.lock();
                    (
                        s.project(project)
                            .map_or("a project".into(), |p| p.name.clone()),
                        s.peer(peer)
                            .map_or("a paired computer".into(), |v| v.peer.name.clone()),
                    )
                };
                self.arrived(project, peer, [files, removed, kept, failed], false);
                let came = crate::units::written(files, folders);
                let text = format!("Received {came} for `{what}` from {who}.");
                if failed == 0 {
                    self.ui.info(text);
                } else {
                    self.ui.warn(format!(
                        "{text} {failed} could not be written; open the log folder in \
                         Settings to see why."
                    ));
                }
            }
            NetEvent::Log(text) => self.ui.info(text),
            NetEvent::ProjectsChanged(text) => {
                self.sync_projects().await;
                self.ui.info(text);
            }
            NetEvent::Sent {
                project,
                files,
                pass,
            } => {
                // Its last transfer shows, and it may match the other copy
                // now.
                self.sync_projects().await;
                match pass {
                    Some(pass) => self.pass_left(pass, project, files),
                    None => self.check_soon(project),
                }
            }
            NetEvent::ContinuousBegan(what) => self.others_began(what),
            NetEvent::ContinuousEnded(what, how, rest) => self.others_ended(what, how, rest),
            NetEvent::Parked { id, name } => self.parked(id, Some(name)),
            NetEvent::Unparked(id) => self.parked(id, None),
            NetEvent::ApproveFiles(ask, mut reply) => {
                let core = self.clone();
                tokio::spawn(async move {
                    tokio::select! {
                        () = reply.closed() => {}
                        result = core.approve(ask) => {let _ = reply.send(result.map(drop).map_err(|r|r.theirs));}
                    }
                });
            }
            NetEvent::RunRemote(ask) => self.run_for_peer(ask),
            NetEvent::RunFiles(ask) => self.files_for_peer(ask),
            NetEvent::Proposal(asked) => self.proposal_asked(asked),
            NetEvent::Scratchpad {
                peer,
                fingerprint,
                note,
                reply,
            } => {
                let _ = reply.send(self.receive_note(peer, &fingerprint, note).await);
            }
            NetEvent::ScratchpadFiles(ask) => self.note_files_for_peer(ask),
            NetEvent::Notification {
                peer,
                fingerprint,
                note,
                reply,
            } => {
                let _ = reply.send(self.receive_notification(peer, &fingerprint, note).await);
            }
            _ => {}
        }
    }
}

pub(super) fn files_word(n: u64) -> String {
    match n {
        1 => "1 file".to_string(),
        n => format!("{n} files"),
    }
}
