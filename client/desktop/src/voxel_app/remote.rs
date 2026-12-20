//! 远程联机接入、事件收取与操作转发。票据只交给联机包，日志与错误消息不可包含票据。

use super::{gamepad, pacing, shell::Shell, Play};
use crate::{overlay::NetAction, overlay::NetHudState, overlay::Overlay};
use crate::{voxel_ui::VoxelUi, voxel_view as view};
use glam::{Vec2, Vec3};
use mw_net::{
    CommandFailure, NetSession, RemoteChunkSource, RemoteConfig, SessionCmd, SessionEvent,
};
use mw_play::{PackConfig, VoxelGame};
use mw_ui::i18n::tr_args;
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

const LOADED_SYNC_INTERVAL: Duration = Duration::from_millis(250);

mod config;
pub(super) use config::parse_connect;

impl Play {
    #[allow(clippy::result_large_err)] // 失败时原样归还窗口外壳以返回标题界面
    pub(super) fn open_remote(
        mut shell: Shell,
        cfg: RemoteConfig,
        high: bool,
    ) -> Result<Self, (Shell, String)> {
        let settings = crate::storage::load_settings().0;
        let (budget, view_cfg) = pacing::requested_view(&settings);
        let radius_h = view_cfg.radius_h;
        let setup = (|| -> Result<_, String> {
            let (models, problems) = crate::voxel_pack::models();
            problems.iter().for_each(|p| eprintln!("{p}"));
            let (source, req_rx) = RemoteChunkSource::pair();
            let game = VoxelGame::open_remote_with_budget(
                &models,
                source.clone(),
                Vec3::ZERO,
                view_cfg,
                PackConfig::default(),
                budget,
            )?;
            let mut overlay = Overlay::new(None);
            overlay.start_audio(crate::voxel_pack::pack_dir());
            overlay.net = Some(NetHudState::connecting());
            let vui = VoxelUi::in_world(&game, None)?;
            for line in view::enable(
                &mut shell.gpu,
                &game.tile_blocks(),
                &game.tile_names(),
                high,
            )? {
                eprintln!("{line}");
            }
            let session = NetSession::connect_with_source(cfg, game.registry_arc(), source, req_rx);
            Ok((game, overlay, vui, session))
        })();
        let (game, overlay, vui, session) = match setup {
            Ok(ready) => ready,
            Err(e) => return Err((shell, e)),
        };
        view::fit_fog(&mut shell.gpu, radius_h);
        let Shell { window, gui, gpu } = shell;
        window.request_redraw();
        let now = Instant::now();
        let mut play = Self {
            window,
            gui,
            gpu,
            world: None,
            game,
            vui,
            notices: mw_ui::NoticeQueue::new(),
            keys: HashSet::new(),
            last: now,
            next_frame: now,
            frame_ms: 0.,
            fps: 0.,
            present: String::new(),
            start: now,
            locked: false,
            mouse: Vec2::ZERO,
            scroll: 0,
            slot: None,
            attack: false,
            shot: false,
            pick: false,
            using: false,
            use_pressed: false,
            holding: String::new(),
            overlay,
            free: false,
            ime: false,
            sprint_tap: false,
            ctrl: [false; 2],
            preedit: false,
            cursor: (0., 0.),
            left_down: false,
            leave: false,
            pad: gamepad::GamepadInput::new(),
            pad_ui: Vec::new(),
            net: Some(session),
            peers: Default::default(),
            last_loaded_sync: now - LOADED_SYNC_INTERVAL,
            thread_auto: settings.thread_auto,
        };
        crate::diag::set_world_meta(false, play.game.enabled_modules());
        play.notices.extend(play.vui.take_notices(), now);
        play.init_settings();
        Ok(play)
    }

    pub(super) fn poll_remote(&mut self) {
        let events = match self.net.as_ref() {
            Some(session) => session.poll_events(),
            None => return,
        };
        for ev in events {
            match ev {
                SessionEvent::StateChanged(state) => self.apply_net_state(state),
                SessionEvent::Chat { lines, status } => self.overlay.remote_chat(lines, status),
                SessionEvent::Spawn { feet } => self.game.apply_remote_spawn(feet),
                SessionEvent::ChunkUpdated {
                    pos,
                    revision,
                    chunk,
                    drops,
                } => self.install_scene(pos, revision, chunk, drops),
                SessionEvent::Wildlife(view) => self.install_wildlife(view),
                SessionEvent::ChunkRevoked { pos } => self.game.revoke_remote_scene(pos),
                SessionEvent::Presence {
                    correction,
                    players,
                    received,
                } => {
                    self.peers
                        .apply(&mut self.game, correction, players, received);
                }
                SessionEvent::Roster { revision, players } => {
                    let ids = players.into_iter().map(|p| p.id.0).collect();
                    self.overlay.set_net_roster(revision, ids);
                }
                SessionEvent::CommandAck { prediction, .. } => {
                    self.game.await_remote_snapshot(prediction.0)
                }
                SessionEvent::CommandErr {
                    prediction,
                    failure,
                    error,
                    ..
                } => {
                    match failure {
                        CommandFailure::NotSent | CommandFailure::NotExecuted => {
                            self.game.reject_remote_edit(prediction.0)
                        }
                        CommandFailure::Unknown => self.game.await_remote_snapshot(prediction.0),
                    }
                    self.push_notice(tr_args("desk.net.cmd_err", &[("error", &error)]));
                }
            }
        }
        self.peers.send(&self.game, self.net.as_ref());
        if self.last_loaded_sync.elapsed() >= LOADED_SYNC_INTERVAL {
            self.last_loaded_sync = Instant::now();
            let loaded = self.game.loaded_chunks();
            if let Some(session) = &self.net {
                session.set_loaded_chunks(loaded);
            }
        }
    }

    pub(super) fn forward_remote_edit(&mut self) {
        let Some(session) = &self.net else { return };
        self.game.send_remote_edits(|pos, block| {
            let pos = [pos.x, pos.y, pos.z];
            let cmd = if block == "base:air" {
                SessionCmd::BreakBlock { pos }
            } else {
                SessionCmd::PlaceBlock {
                    pos,
                    block: block.to_owned(),
                }
            };
            session.send(cmd).map(|key| key.0)
        });
    }

    pub(super) fn handle_net_action(&mut self, action: NetAction) {
        match action {
            NetAction::Reconnect => {
                if let Some(session) = &self.net {
                    session.reconnect();
                }
            }
            NetAction::ReturnToTitle => {
                if let Some(session) = &self.net {
                    session.disconnect();
                }
                self.leave = true;
            }
        }
    }
}
