//! 远端联机事件接收、帧后同步、状态字段附加与工具 Schema。

use super::{RemoteLink, USE};
use crate::session::Session;
use mw_items::{ItemRegistry, PlayerInv};
use mw_net::{Aboard, CommandFailure, PlayerPose, SessionEvent, SessionState};
use mw_net_glue::{apply_world, edit_cmd, note_edits, session_cmd, Applied};
use mw_play::{FrameOutput, LockWindow, QuickReply, RemoteCmd, Tell, VoxelGame};
use mw_world::{BlockPos, Coord};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
mod after;
pub(crate) use after::attach_meta;
pub(crate) use after::remote_tool_schemas;

const LOADED_SYNC_INTERVAL: Duration = Duration::from_millis(250);

impl RemoteLink {
    pub(crate) fn receive(
        &mut self,
        game: &mut VoxelGame,
        items: &ItemRegistry,
        inv: &mut PlayerInv,
    ) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let mut left = Vec::new();
        for event in session.poll_events() {
            match apply_world(game, session, event, None) {
                Applied::Done | Applied::BoxStale | Applied::DimensionChanged => continue,
                Applied::Spawned => {
                    let p = game.player();
                    let feet = p.body.pos.to_array();
                    session.set_pose(Some(PlayerPose {
                        feet,
                        yaw: p.look.yaw.rem_euclid(std::f32::consts::TAU),
                        pitch: p.look.pitch,
                        crouching: p.body.crouching,
                        prone: p.body.prone,
                        ..Default::default()
                    }));
                    let [x, y, z] = feet.map(|v| v.floor() as Coord);
                    let c = BlockPos::new(x, y, z).chunk();
                    let chunks = (-1..=1)
                        .flat_map(|dx| (-1..=1).map(move |dz| c.offset([dx, 0, dz])))
                        .collect();
                    session.set_loaded_chunks(chunks);
                    continue;
                }
                Applied::Players { players, .. } => {
                    self.peers = players;
                    continue;
                }
                Applied::Left(ev) => left.push(ev),
            }
        }
        for ev in left {
            self.handle_event(game, ev);
        }
        if self.pending.is_empty() {
            if let Some(data) = self.inventory.take() {
                match mw_play::decode_server_inventory(items, &data) {
                    Ok(next) => {
                        *inv = next;
                        game.adopt_server_selection(inv.selected);
                        self.inventories += 1;
                    }
                    Err(e) => {
                        self.lost = Some(e.clone());
                        self.last_disconnect_reason = Some(e.clone());
                        self.state = SessionState::Disconnected { reason: e };
                    }
                }
            }
        }
    }

    fn handle_event(&mut self, game: &mut VoxelGame, event: SessionEvent) {
        match event {
            SessionEvent::ChestContents { pos, data, .. } => {
                self.chest_wait = self.chest_wait.saturating_sub(1);
                self.chest = data.map(|d| (pos, d));
            }
            SessionEvent::ChestQueryFailed { .. } => {
                self.chest_wait = self.chest_wait.saturating_sub(1);
            }
            SessionEvent::MachineContents { pos, data, .. } => {
                let bytes = data.as_deref().unwrap_or_default();
                if !game.apply_remote_casting(pos, bytes) {
                    self.machine = Some((pos, data));
                }
            }
            SessionEvent::Inventory { data, .. } => self.inventory = Some(data),
            SessionEvent::Roster { players, names, .. } => {
                self.roster = players
                    .into_iter()
                    .zip(names.into_iter().chain(std::iter::repeat(String::new())))
                    .map(|(_, n)| {
                        if n.is_empty() {
                            "anonymous".to_owned()
                        } else {
                            n
                        }
                    })
                    .collect();
            }
            SessionEvent::CommandAck { prediction, .. } => {
                if self.pending.remove(&prediction) == Some(Tell::Respawn) {
                    game.remote_respawned();
                }
                game.await_remote_snapshot(prediction.0);
                self.outcomes.insert(prediction, Ok(()));
            }
            SessionEvent::CommandErr {
                prediction,
                failure,
                error,
                ..
            } => {
                if let Some(tell) = self.pending.remove(&prediction) {
                    game.remote_refused(tell);
                }
                match failure {
                    CommandFailure::Unknown => game.await_remote_snapshot(prediction.0),
                    _ => game.reject_remote_edit(prediction.0),
                }
                self.outcomes.insert(prediction, Err(error));
            }
            SessionEvent::Died { relic, cause, .. } => {
                let _ = game.remote_death(relic, cause);
            }
            SessionEvent::HandshakeRejected { mismatch, .. } => {
                let reason = format!("握手被拒绝：{mismatch}");
                self.lost = Some(reason.clone());
                self.last_disconnect_reason = Some(reason.clone());
                self.state = SessionState::Disconnected { reason };
            }
            SessionEvent::StateChanged(state) => {
                if let SessionState::Disconnected { reason } = &state {
                    self.lost = Some(reason.clone());
                    self.last_disconnect_reason = Some(reason.clone());
                    game.suspend_remote();
                } else if matches!(state, SessionState::Connected { .. }) {
                    self.lost = None;
                    self.last_disconnect_reason = None;
                }
                self.state = state;
            }
            SessionEvent::ServerCommandResult { ok, message, .. } => {
                self.replies.push((ok, message));
            }
            _ => {}
        }
    }

    pub(crate) fn send(&mut self, game: &mut VoxelGame, dt: f32) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        if !game.remote_ready() {
            return;
        }
        let player = game.player();
        session.set_pose(Some(PlayerPose {
            feet: player.body.pos.to_array(),
            yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: player.look.pitch,
            crouching: player.body.crouching,
            prone: player.body.prone,
            aboard: game.deck_pose().map(|d| Aboard {
                space: d.space,
                feet: d.feet,
                yaw: d.yaw.rem_euclid(std::f32::consts::TAU),
                pitch: d.pitch,
            }),
            ..Default::default()
        }));
        if self.last_loaded_sync.elapsed() >= LOADED_SYNC_INTERVAL {
            self.last_loaded_sync = Instant::now();
            session.set_loaded_chunks(game.loaded_chunks());
        }
        session.ask_vehicles(game.vehicle_ask());
        session.steer(game.helm_ask());
        let pending = &mut self.pending;
        game.send_remote_edits(|pos, block, click| {
            let key = session.send(edit_cmd([pos.x, pos.y, pos.z], block, click))?;
            pending.insert(key, Tell::Quiet);
            Some(key.0)
        });
        for pos in game.take_remote_queries() {
            session.query_machine(pos);
        }
        let mut cmds: Vec<RemoteCmd> = game.remote_select_cmd().into_iter().collect();
        cmds.extend(game.remote_use_cmds());
        cmds.extend(game.remote_attack_cmd());
        cmds.extend(game.remote_pickups_limited((dt * 1000.) as u32, session.auto_pickup_limit()));
        for cmd in cmds {
            let target = game.seen_target(&cmd);
            let tell = cmd.tell();
            if let Some(key) = session.send_seen(session_cmd(cmd), target) {
                self.pending.insert(key, tell);
            }
        }
        note_edits(game, session);
    }
}
