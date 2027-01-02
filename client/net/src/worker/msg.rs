//! 处理主线程交来的一条消息。

use super::{Worker, WorkerMsg, INITIAL_BACKOFF_MS};
use crate::{SessionEvent, SessionState};
use mw_network::authority::AuthorityCommand;
use std::time::Instant;

impl Worker {
    /// 返回 `false` 表示会话结束。
    pub(super) fn handle_msg(&mut self, msg: WorkerMsg) -> bool {
        match msg {
            WorkerMsg::Disconnect | WorkerMsg::Finish => {
                self.actors = None;
                self.connected = false;
                self.wardrobe.reset();
                self.outbox.pause();
                self.srv_outbox.pause();
                self.reset_scenes();
                self.emit(SessionEvent::StateChanged(SessionState::Disconnected {
                    reason: "disconnected".to_owned(),
                }));
                return false;
            }
            WorkerMsg::Reconnect => {
                self.reset_scenes();
                self.reset_actors();
                self.connected = false;
                self.wardrobe.reset();
                self.outbox.pause();
                self.srv_outbox.pause();
                self.attempt = 0;
                self.backoff_ms = INITIAL_BACKOFF_MS;
                self.next_retry_at = Some(Instant::now());
                self.cooldowns.clear();
                self.emit(SessionEvent::StateChanged(SessionState::Connecting));
            }
            WorkerMsg::SetLoadedChunks {
                serial,
                chunks,
                ack_seq,
            } => {
                // 传送后主线程可能还没收到新落点，旧清单不能撤掉新场景的区块。
                if self.connected && serial == self.presence.spawn_serial {
                    self.apply_loaded_chunks(chunks, ack_seq);
                }
            }
            WorkerMsg::RefreshChunks(chunks) => self.vehicles.refresh(chunks),
            WorkerMsg::RepairGround(serial, mut chunks) => {
                if self.connected && serial == self.presence.spawn_serial {
                    chunks.retain(|p| self.loaded.contains(p) && self.views.contains_key(p));
                    if !chunks.is_empty() {
                        self.vehicles.poke();
                        self.refetch_batch(&chunks);
                    }
                }
            }
            WorkerMsg::QueryChest(pos) => self.enqueue_chest_query(pos),
            WorkerMsg::QueryMachine(pos) => self.enqueue_machine_query(pos),
            WorkerMsg::QueryVault(pos, plan) => self.queued_vault = Some((pos, plan)),
            WorkerMsg::Quest(have, command) => self.quests.push(have, command),
            WorkerMsg::SetWardrobe(look) => self.wardrobe.set(look),
            WorkerMsg::FetchWardrobeSnapshot => self.wardrobe.request_snapshot(),
            WorkerMsg::QueryInspect(target) => self.queued_inspect = Some(target),
            WorkerMsg::EnableActors(max_chunks, local_kinds, chunks, feed) => {
                self.actors = None;
                self.actors = Some(super::actors::Actors::new(
                    max_chunks,
                    local_kinds,
                    chunks,
                    feed,
                ));
            }
            WorkerMsg::SetActorChunks(chunks) => {
                if let Some(actors) = &mut self.actors {
                    actors.set_chunks(chunks);
                }
            }
            WorkerMsg::DisableActors => self.actors = None,
            WorkerMsg::Hold(held) => self.held = held,
            WorkerMsg::NetsimChanged => self.polls.trigger_latency(),
            WorkerMsg::QueryMainline => self.polls.trigger_mainline(),
            WorkerMsg::SyncWildlife(reply) => self.request_wildlife_sync(reply),
            WorkerMsg::SendCmd(prediction, cmd, sent) => {
                let mut cmd = cmd.into_authority();
                if let AuthorityCommand::Attack { at_ms, .. } = &mut cmd {
                    *at_ms = sent;
                }
                self.queue_cmd(prediction, cmd);
            }
            WorkerMsg::SendChat { serial, .. } | WorkerMsg::SendServerCmd { serial, .. }
                if serial < self.min_server_serial =>
            {
                self.emit(SessionEvent::ChatErr {
                    error: "server restarted, request canceled".to_owned(),
                });
            }
            WorkerMsg::SendChat { kind, text, .. } => self.enqueue_chat(kind, text),
            WorkerMsg::SendServerCmd { line, .. } => self.queued_srv_cmds.push_back(line),
        }
        true
    }
}
