//! 逐帧收取联机事件，分派给场景、背包、窗口和提示。

use super::{Play, LOADED_SYNC_INTERVAL};
use crate::voxel_app::wire::Handled;
use mw_net::{SessionEvent, SessionState};
use mw_net_glue::{apply_world, Applied};
use mw_ui::i18n::{tr, tr_args};
use std::time::Instant;

impl Play {
    pub(in crate::voxel_app) fn poll_remote(&mut self) {
        crate::probe::timed("net.events", || self.drain_remote());
    }

    /// 暂停后拉齐已入队的环境事件并同步显示时钟与天空相位。
    pub(crate) fn sync_paused_clock(&mut self) {
        if self.vui.ui.active {
            self.poll_remote();
        }
        self.overlay
            .clock
            .sync_from_environment(&self.game.environment_view());
        self.overlay.clock.freeze(self.game.time_frozen());
        self.gpu.set_time_of_day(self.overlay.clock.fraction());
    }

    /// 世界那部分已经装上，处理界面这边剩下的事。
    pub(in crate::voxel_app) fn on_applied(&mut self, applied: Applied) {
        let ev = match applied {
            Applied::Done => return,
            Applied::BoxStale => {
                self.remote_inv.chest_dirty = true;
                return;
            }
            Applied::Spawned => {
                self.on_server_limits();
                return;
            }
            // 叠加层下一帧按新的活动维度换小地图与路标。
            Applied::DimensionChanged => {
                self.peers.dimension_changed();
                self.moving.clear_remote_pose_history();
                return;
            }
            Applied::Players { players, received } => {
                for gone in self.peers.apply_and_prune(&self.game, players, received) {
                    self.moving.clear_remote_outfit_history(gone);
                }
                // 这条回来说明服务端认了本机的位置，传送之类的指令此时才办得了。
                self.send_entry_commands();
                return;
            }
            Applied::Left(ev) => ev,
        };
        let ev = match self.wire(|w| w.handle(ev)) {
            Some(Handled::Left(ev)) => ev,
            // 服务端已让玩家复活：收起死亡画面，随后的入场事件带来落点。
            Some(Handled::Respawned) => {
                self.overlay.on_respawn();
                self.sync_cursor();
                return;
            }
            _ => return,
        };
        match ev {
            SessionEvent::HandshakeAccepted { .. } => {}
            SessionEvent::HandshakeRejected { mismatch, .. } => {
                let msg = tr_args(
                    "desk.net.handshake_rejected",
                    &[("error", &mismatch.to_string())],
                );
                self.apply_net_state(SessionState::Disconnected {
                    reason: msg.clone(),
                });
                self.push_notice(msg);
            }
            SessionEvent::StateChanged(state) => self.apply_net_state(state),
            SessionEvent::Waypoints(book) => self.overlay.adopt_points(&book),
            SessionEvent::Quests(snapshot) => self.adopt_quests(&snapshot),
            SessionEvent::QuestFailed(_) => self.push_notice(tr("ui.quest.failed")),
            SessionEvent::Held(list) => self.peers.hold(list),
            SessionEvent::Armor(list) => self.peers.wear(list),
            SessionEvent::Dig(list) => self.peers.set_digs(list),
            SessionEvent::Locator(state) => self.peers.set_locator(state),
            SessionEvent::Wardrobe(snap) => {
                for changed in self.peers.apply_wardrobe(snap) {
                    self.moving.clear_remote_outfit_history(changed);
                }
            }
            SessionEvent::Roster {
                revision,
                players,
                names,
            } => {
                self.remote_inv.chest_dirty |= self
                    .game
                    .remote_vacuum_publication(revision, self.vui.open_box_pos());
                let rows: Vec<_> = players.iter().map(|p| p.id.0).zip(names).collect();
                self.update_lan_players(&rows);
                self.overlay.set_net_roster(revision, rows);
                crate::probe::bundle_players(&self.overlay.chat.names.players);
            }
            SessionEvent::Died { relic, cause, .. } => self.on_remote_death(relic, cause),
            other => self.handle_remote_chat_event(other),
        }
    }

    fn drain_remote(&mut self) {
        self.tend_host();
        self.tick_quests();
        let Some(session) = self.net.as_ref() else {
            return;
        };
        for ev in session.poll_frame_events() {
            crate::probe::bundle_msg(
                mw_net::optrace::bundle::MsgDir::Rx,
                event_tag(&ev),
                0,
                !matches!(
                    ev,
                    SessionEvent::HandshakeRejected { .. } | SessionEvent::ChatErr { .. }
                ),
            );
            let Some(session) = self.net.as_ref() else {
                return;
            };
            let applied = apply_world(&mut self.game, session, ev, self.vui.open_box_pos());
            self.on_applied(applied);
        }
        self.peers.send(&self.game, self.net.as_ref());
        self.ask_vehicles();
        #[cfg(feature = "factory")]
        self.ask_motions();
        if self.last_loaded_sync.elapsed() >= LOADED_SYNC_INTERVAL {
            self.last_loaded_sync = Instant::now();
            let loaded = self.game.loaded_chunks();
            if let Some(session) = &self.net {
                session.set_loaded_chunks(loaded);
            }
        }
    }
}

/// 仅提取消息头类别名，绝不接触聊天文本、玩家名、地址或载荷内容。
fn event_tag(ev: &SessionEvent) -> &'static str {
    match ev {
        SessionEvent::HandshakeAccepted { .. } => "handshake_ok",
        SessionEvent::HandshakeRejected { .. } => "handshake_reject",
        SessionEvent::ChatMessage { .. } => "chat_msg",
        SessionEvent::ChatErr { .. } => "chat_err",
        SessionEvent::ServerCommandResult { .. } => "server_cmd",
        SessionEvent::StateChanged(_) => "state",
        SessionEvent::Spawn { .. } => "spawn",
        SessionEvent::ChunkUpdated { .. } => "chunk_update",
        SessionEvent::Bobbers { .. } => "bobbers",
        SessionEvent::Wildlife(_) => "wildlife",
        SessionEvent::ActorDeaths(_) => "actor_deaths",
        SessionEvent::Village(_) => "village",
        SessionEvent::Waypoints(_) => "waypoints",
        SessionEvent::Mainline { .. } => "mainline",
        SessionEvent::Fuses(_) => "fuses",
        SessionEvent::Vehicles(_) => "vehicles",
        SessionEvent::Drops(_) => "drops",
        SessionEvent::Guns(_) => "guns",
        SessionEvent::Helm(_) => "helm",
        SessionEvent::Motions(_) => "motions",
        SessionEvent::PipeCargo(_) => "pipe_cargo",
        SessionEvent::DeckBlocks { .. } => "deck_blocks",
        SessionEvent::Decks { .. } => "decks",
        SessionEvent::SceneClearing => "scene_clear",
        SessionEvent::ChunkRevoked { .. } => "chunk_revoke",
        SessionEvent::Presence { .. } => "presence",
        SessionEvent::Held(_) => "held",
        SessionEvent::Armor(_) => "armor",
        SessionEvent::Dig(_) => "dig",
        SessionEvent::Locator(_) => "locator",
        SessionEvent::Wardrobe(_) => "wardrobe",
        SessionEvent::DimensionChanged { .. } => "dimension",
        SessionEvent::Roster { .. } => "roster",
        SessionEvent::Inventory { .. } => "inventory",
        SessionEvent::NearbyStock(_) => "nearby",
        SessionEvent::Progress(_) => "progress",
        SessionEvent::Died { .. } => "died",
        SessionEvent::Vitals { .. } => "vitals",
        SessionEvent::ChestContents { .. } => "chest",
        SessionEvent::ChestQueryFailed { .. } => "chest_err",
        SessionEvent::MachineContents { .. } => "machine",
        SessionEvent::MachineQueryFailed { .. } => "machine_err",
        SessionEvent::VaultContents { .. } => "vault",
        SessionEvent::VaultQueryFailed { .. } => "vault_err",
        SessionEvent::Quests(_) => "quests",
        SessionEvent::QuestFailed(_) => "quest_err",
        SessionEvent::CommandAck { .. } => "cmd_ack",
        SessionEvent::CommandErr { .. } => "cmd_err",
    }
}
