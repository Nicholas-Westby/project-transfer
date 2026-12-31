//! Where each request from the UI goes.

use super::{Action, Core};

impl Core {
    pub(super) async fn handle(&self, a: Action) -> anyhow::Result<()> {
        match a {
            Action::RunConfiguration(p, cmd, op, path, settings) => {
                self.run_configuration(p, cmd, op, &path, settings).await
            }
            Action::Backup(path, settings) => self.backup(&path, settings).await,
            Action::Restore(path, settings) => self.restore(&path, settings),
            Action::ConfigurationCommand(p, id, op, description) => {
                self.configuration_command(p, id, op, description).await
            }
            Action::ContinuousCommand(p, id, set, description) => {
                self.continuous_command(p, id, set, &description).await
            }
            Action::RunContinuous(p, id) => self.run_continuous(p, id).await,
            Action::StopTheirs(id) => {
                self.stop_theirs(id);
                Ok(())
            }
            Action::Rename(name) => self.rename(name).await,
            Action::SetProjectsFolder(p) => self.set_projects_folder(p).await,
            Action::SetTheme(t) => self.set_theme(t).await,
            Action::SetRecovery(prefs) => self.set_recovery(prefs).await,
            Action::SuggestPaths(id, root, typed) => {
                self.suggest_paths(id, root, typed);
                Ok(())
            }
            Action::ExplainPath(query) => {
                self.explain_path(*query);
                Ok(())
            }
            Action::ShowRecovery => self.recovery_action(None, false),
            Action::ClearRecovery => self.recovery_action(None, true),
            Action::RecoverFile(id, dest) => self.recovery_action(Some((id, dest)), false),
            Action::SetControlApi(on) => self.set_control_api(on).await,
            Action::SetRemoteTimeout(time) => self
                .update_settings(|s| s.remote_timeout = time)
                .await
                .map(drop),
            Action::SetControlTransfers(on) => self.set_control_transfers(on).await,
            Action::SetProjectSort(sort) => self.set_project_sort(sort).await,
            Action::SetListWidth(width) => self.set_list_width(width).await,
            Action::SetTextSize(size) => self.set_text_size(size).await,
            Action::WrapLines(on) => self.update_settings(|s| s.unwrapped = !on).await.map(drop),
            Action::OrderCommands(id, order) => {
                anyhow::ensure!(order.valid(), "Give each group a different name.");
                self.update_settings(|s| {
                    s.command_order.insert(id, order);
                })
                .await?;
                Ok(())
            }
            Action::FoldCommands(id, what, folded) => {
                self.update_settings(|s| {
                    if let Some(order) = s.command_order.get_mut(&id) {
                        order.fold(&what, folded);
                    }
                })
                .await?;
                Ok(())
            }
            Action::SetCommandView(view) => self
                .update_settings(|s| s.command_view = view)
                .await
                .map(drop),
            Action::SetProjectOrder(order) => self.set_project_order(order).await,
            Action::GroupProjects(edit) => self.edit_project_groups(edit).await,
            Action::SetIgnores {
                extra,
                conditional,
                always_include,
                removed_defaults,
            } => {
                self.set_ignores(extra, conditional, always_include, removed_defaults)
                    .await
            }
            Action::SetInputTypes(types) => self.set_input_types(types).await,
            Action::SaveSecret(secret, to) => self.save_secret(secret, to).await,
            Action::DeleteSecret(id) => self.delete_secret(id).await,
            Action::AddIgnore {
                project,
                pattern,
                alongside,
            } => self.add_ignore(project, pattern, alongside).await,
            Action::SetProjectIgnores(id, list) => self.set_project_ignores(id, list).await,
            Action::OpenLogFolder => self.open_log_folder(),
            Action::RevealFolder(p, f) => self.reveal_folder(p, f).await,
            Action::CheckForUpdate => {
                self.check_for_update();
                Ok(())
            }
            Action::InstallUpdate => {
                self.install_update();
                Ok(())
            }
            Action::SetWatch {
                on,
                every_min,
                shown_group,
            } => self.set_watch(on, every_min, shown_group).await,
            Action::Star(id, on) => self.star(id, on).await,
            Action::CheckChanges(Some(id)) => {
                self.check_soon(id);
                Ok(())
            }
            Action::CheckChanges(None) => {
                self.check_all();
                Ok(())
            }

            Action::SelectPeer(id) => self.select_peer(id).await,
            Action::Pair {
                target,
                requested,
                offered,
            } => {
                self.start_pair(target, requested, offered);
                Ok(())
            }
            Action::ConfirmPairCode(matches) => {
                self.confirm_code(matches);
                Ok(())
            }
            Action::DismissPairing => {
                self.dismiss_pairing();
                Ok(())
            }
            Action::AddByAddress(text) => {
                tokio::spawn(self.clone().add_by_address(text));
                Ok(())
            }
            Action::AnswerPair(answer) => {
                self.answer_pair(answer);
                Ok(())
            }
            Action::DismissPairPrompt => {
                self.dismiss_prompt();
                Ok(())
            }
            Action::MorePairTime => {
                self.more_pair_time();
                Ok(())
            }
            Action::Unpair(id) => self.unpair(id).await,
            Action::SetAllows(id, p) => self.set_allows(id, p).await,

            Action::CreateProject { name, folder } => self.create_project(name, folder).await,
            Action::RenameProject(id, name) => self.rename_project(id, name).await,
            Action::SetDescription(id, text) => self.set_description(id, text).await,
            Action::DeleteProject(id) => self.delete_project(id).await,
            Action::AddFolder(id, path) => self.add_folder(id, path).await,
            Action::RemoveFolder(id, f) => self.remove_folder(id, f).await,
            Action::SetFolderPath(id, f, path) => self.set_folder_path(id, f, path).await,
            Action::SetPrimary(id, f) => self.set_primary(id, f).await,
            Action::SyncDetails(id) => self.sync_details(id),
            Action::SetPeerFolderPath(id, f, path) => self.set_peer_folder(id, f, path),

            Action::Prepare(req) => self.prepare(req, false, None),
            Action::PrepareSync(req) => self.prepare(req, true, None),
            Action::Transfer(req, seen) => self.prepare(req, false, Some(seen)),
            Action::DismissArrivals(ids) => {
                let kept = |a: &super::Arrival| !ids.contains(&a.id);
                self.ui.update(|s| s.arrivals.retain(kept));
                Ok(())
            }
            Action::PrepareBatch(req) => self.prepare_batch(req),
            Action::Execute => self.execute(),
            Action::CancelTransfer => {
                self.cancel_transfer();
                Ok(())
            }
            Action::DismissTransfer => {
                self.dismiss_transfer();
                Ok(())
            }
            Action::Tick {
                project,
                folder,
                rel,
                ticked,
            } => {
                let c = super::transfer_slot::Choice {
                    project,
                    folder,
                    rel,
                    ticked,
                };
                self.choose(vec![c]);
                Ok(())
            }
            Action::TickLines {
                project,
                lines,
                ticked,
            } => {
                let line = |(folder, rel)| super::transfer_slot::Choice {
                    project,
                    folder,
                    rel,
                    ticked,
                };
                self.choose(lines.into_iter().map(line).collect());
                Ok(())
            }
            Action::OpenFile(ask) => {
                self.open_file(ask);
                Ok(())
            }
            Action::CloseFile => {
                self.close_file();
                Ok(())
            }

            Action::SaveChain(edit) => self.save_chain(*edit).await,
            Action::RunChain(p, id, hash, args) => self.run_chain(p, id, hash, args).await,
            Action::AddCommand(p, text) => self.add_command(p, text, Vec::new(), false).await,
            Action::AddCommandFor(p, text, computers, gated) => {
                self.add_command(p, text, computers, gated).await
            }
            Action::ClearHistory(project, row) => {
                self.ui.update(|s| s.history.clear(project, row));
                Ok(())
            }
            Action::AnswerRun(id, allow) => {
                self.answer_run(id, allow);
                Ok(())
            }
            Action::AddSharedCommand(p, text) => {
                self.add_shared_command(p, text, vec![], false).await
            }
            Action::AddSharedFor(p, text, ids, gated) => {
                self.add_shared_command(p, text, ids, gated).await
            }
            Action::EditCommand(p, c, text) => self.edit_command(p, c, text, None).await,
            Action::EditRemote(p, c, text, ids, gated) => {
                let paired = self
                    .paired_among(&ids)
                    .await
                    .into_iter()
                    .map(|(id, _)| id)
                    .collect();
                self.edit_command(p, c, text, Some((paired, gated))).await?;
                self.stop_runs_taken_back().await;
                Ok(())
            }
            Action::DeleteCommand(p, c) => self.delete_command(p, c).await,
            Action::ShareCommand(p, c) => self.share_command(p, c).await,
            Action::UnlinkCommand(p, c) => self.unlink_command(p, c).await,
            Action::LinkSharedCommand(p, s) => self.link_shared_command(p, s).await,
            Action::CopySharedCommand(p, s) => self.copy_shared_command(p, s).await,
            Action::EditSharedCommand(s, text) => self.edit_shared_command(s, text).await,
            Action::DeleteSharedCommand(s) => self.delete_shared_command(s).await,
            Action::RunCommand(p, c, confirmed, values, files) => {
                self.run_command(p, c, confirmed, values, files).await
            }
            Action::StopCommand(c) => {
                self.stop_command(c);
                Ok(())
            }
            Action::AllowRemoteRuns(p, c, computers) => {
                self.allow_remote_runs(p, c, computers).await
            }
            Action::LetCommandTravel(p, c) => self.let_command_travel(p, c).await,
            Action::ConfigureCompare(p, grant) => {
                self.let_files(p, grant, super::GrantKind::Compare).await
            }
            Action::ConfigureStatus(p, grant) => {
                self.let_files(p, grant, super::pull_files::GrantKind::Status)
                    .await
            }
            Action::ConfigureEnvironment(p, grant) => {
                self.let_files(p, grant, super::GrantKind::Environment)
                    .await
            }
            Action::ConfigureFiles(p, push, grant) => {
                self.let_files(
                    p,
                    grant,
                    if push {
                        super::pull_files::GrantKind::Push
                    } else {
                        super::pull_files::GrantKind::Pull
                    },
                )
                .await
            }
            Action::LetPullFiles(p, computers) => {
                self.let_files(
                    p,
                    super::FileGrant {
                        computers,
                        ..Default::default()
                    },
                    super::pull_files::GrantKind::Pull,
                )
                .await
            }
            Action::LetPushFiles(p, computers) => {
                self.let_files(
                    p,
                    super::FileGrant {
                        computers,
                        ..Default::default()
                    },
                    super::pull_files::GrantKind::Push,
                )
                .await
            }
            Action::RunRemote { peer, run, files } => {
                let files = self.files_to_send(peer, &run, &files)?;
                self.run_remote(super::RemoteAsk { peer, run, files })
            }
            Action::StopRemote(peer, project, c) => {
                self.stop_remote((peer, project, c));
                Ok(())
            }
            Action::Proposal(d) => self.decide_proposal(d).await,
            Action::SetTakeProposals(on) => self.set_take_proposals(on).await,
            Action::SetProposalPreferences(text) => self.set_proposal_preferences(&text).await,
            Action::SetSounds(on) => self.set_sounds(on).await,
            Action::SetAwaySounds(level) => self
                .update_settings(|s| s.away_sounds = level)
                .await
                .map(drop),
            Action::Scratchpad(id, change) => {
                self.edit_scratchpad(id, change);
                Ok(())
            }
            Action::StopNote(request) => {
                self.stop_note(request);
                Ok(())
            }
            Action::ShowNoteFiles(id) => self.show_note_files(id),
            Action::SetReceiveNotes(on) => self
                .update_settings(|s| s.block_scratchpad = !on)
                .await
                .map(drop),
            Action::SetTours(on) => self.update_settings(|s| s.hide_tours = !on).await.map(drop),
            Action::SetNotifications(prefs) => self.set_notifications(prefs).await,
            Action::PreviewNotification(style, kind) => {
                if self.shared.settings.read().await.sounds != crate::model::Sounds::Muted {
                    self.speaker.notification(style, kind);
                }
                Ok(())
            }
            Action::DismissNotifications(ids) => {
                self.ui.update(|s| {
                    std::sync::Arc::make_mut(&mut s.notifications).retain(|n| !ids.contains(&n.id));
                });
                Ok(())
            }
        }
    }
}
