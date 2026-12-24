//! 自查接本地服务：开一个单人世界，走和游戏里一样的会话与界面转发。
//!
//! 摆场景的事（放方块、给物品、拨钟、换模式）一律发服务端指令，改动才算数。

use crate::headless_host::TempDir;
use crate::voxel_app::wire::{Handled, RemoteInv, Wire};
use crate::voxel_ui::VoxelUi;
use mw_local_host::{LocalHost, NewWorldSpec};
use mw_net::{NetSession, PlayerPose, RemoteChunkSource, SessionEvent};
use mw_net_glue::{apply_world, Applied};
use mw_play::VoxelGame;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use std::path::Path;
use std::time::{Duration, Instant};

/// 多久向服务端报一次已装好的区块。
const SYNC: Duration = Duration::from_millis(250);

/// 接着本地服务的那一头。字段按此顺序析构：先断会话，再停服务，最后删目录。
pub(crate) struct Link {
    pub(super) session: NetSession,
    _host: LocalHost,
    pub(super) inv: RemoteInv,
    synced: Instant,
    /// 指令回话：成败和原文。
    pub(super) replies: Vec<(bool, String)>,
    /// 最近一次直接问的机器内容：里层 `None` 表示那里不是机器。
    pub(super) asked: Option<(BlockPos, Option<Option<Vec<u8>>>)>,
    _dir: Option<TempDir>,
}

/// 开世界并连上，作弊指令打开。`save` 为空时按种子新建一个超平坦世界。
pub(crate) fn open(
    models: &Models,
    save: Option<&Path>,
    seed: i64,
    view: StreamConfig,
) -> Result<(Link, VoxelGame), String> {
    let temp = save.is_none().then(TempDir::new);
    let dir = match (save, &temp) {
        (Some(dir), _) => dir.to_path_buf(),
        (None, Some(temp)) => {
            let spec = NewWorldSpec {
                preset: "flat".into(),
                ..NewWorldSpec::new(seed)
            };
            mw_local_host::create(&temp.0, &spec)?;
            temp.0.clone()
        }
        (None, None) => return Err("自查没有可开的世界".into()),
    };
    mw_local_host::save_cheats(&dir, true).map_err(|e| e.to_string())?;
    let host = LocalHost::open(crate::headless_host::host_config(dir)?)?;
    let packs = mw_play::pack_config_from_requirements(host.requirements())?;
    let (source, wanted) = RemoteChunkSource::pair();
    let game = VoxelGame::open_remote(models, source.clone(), glam::Vec3::ZERO, view, packs)?;
    let session =
        NetSession::connect_local(host.owner_config(), game.registry_arc(), source, wanted);
    let link = Link {
        session,
        _host: host,
        inv: RemoteInv::default(),
        synced: Instant::now(),
        replies: Vec::new(),
        asked: None,
        _dir: temp,
    };
    Ok((link, game))
}

impl Link {
    /// 一帧之前：收服务端的东西装进游戏和界面。返回要显示的提示。
    pub(crate) fn receive(&mut self, game: &mut VoxelGame, vui: &mut VoxelUi) -> Vec<String> {
        let mut notices = Vec::new();
        for event in self.session.poll_events() {
            let event = match apply_world(game, &self.session, event, vui.open_box_pos()) {
                Applied::Left(event) => event,
                Applied::BoxStale => {
                    self.inv.stale();
                    continue;
                }
                _ => continue,
            };
            if let SessionEvent::MachineContents { pos, data, .. } = &event {
                let at = BlockPos::new(pos[0], pos[1], pos[2]);
                if let Some((_, answer)) = self.asked.as_mut().filter(|(p, _)| *p == at) {
                    *answer = Some(data.clone());
                    continue;
                }
            }
            let mut wire = Wire {
                vui,
                game,
                session: &self.session,
                inv: &mut self.inv,
                notices: &mut notices,
            };
            match wire.handle(event) {
                Handled::Left(SessionEvent::ServerCommandResult { ok, message, .. }) => {
                    self.replies.push((ok, message));
                }
                // 服务端办不了事时常用只发给本人的公告说明。
                Handled::Left(SessionEvent::ChatMessage { text, .. }) => wire.notices.push(text),
                _ => {}
            }
        }
        notices
    }

    /// 一帧之后：上报位姿和已装区块，把改动与界面操作发出去。返回要显示的提示。
    pub(crate) fn send(&mut self, game: &mut VoxelGame, vui: &mut VoxelUi, dt: f32) -> Vec<String> {
        let mut notices = Vec::new();
        if !game.remote_ready() {
            return notices;
        }
        let player = game.player();
        self.session.set_pose(Some(PlayerPose {
            feet: player.body.pos.to_array(),
            yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: player.look.pitch,
            crouching: player.body.crouching,
            prone: player.body.prone,
            ..Default::default()
        }));
        if self.synced.elapsed() >= SYNC {
            self.synced = Instant::now();
            self.session.set_loaded_chunks(game.loaded_chunks());
        }
        let session = &self.session;
        game.send_remote_edits(|pos, block, click| {
            let pos = [pos.x, pos.y, pos.z];
            let cmd = mw_net_glue::edit_cmd(pos, block, click);
            session.send(cmd).map(|key| key.0)
        });
        Wire {
            vui,
            game,
            session: &self.session,
            inv: &mut self.inv,
            notices: &mut notices,
        }
        .forward(dt);
        notices
    }
}
