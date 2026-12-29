//! 开服并接上会话。调用方可以两边各带上自己的玩法包。

use super::{view, Headless, TICKET};
use glam::Vec3;
use mw_net::{LocalConfig, NetSession, RemoteChunkSource};
use mw_network::authority::{AuthorityConfig, AuthorityGrants, AuthorityService, ServerPacks};
use mw_play::{GameplayPack, VoxelGame};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, Coord};
use std::{collections::BTreeMap, path::Path};

/// 调用方编进来的玩法包。两边的清单要一致，否则打不开。
#[derive(Default)]
pub struct CustomPacks {
    /// 服务端的规则与内容。
    pub server: ServerPacks,
    /// 客户端的同一批内容。
    pub client: Vec<Box<dyn GameplayPack>>,
}

impl Headless {
    /// 用进程内服务打开 `dir` 里已经建好的世界，返回画面这边的游戏。
    /// `cheats` 决定能不能用作弊指令。
    pub fn open(dir: &Path, view: StreamConfig, cheats: bool) -> Result<(Self, VoxelGame), String> {
        Self::open_with(&Models::default(), dir, view, cheats)
    }

    /// 同 [`Self::open`]，画面按 `models` 装配；要出图的调用方用。
    pub fn open_with(
        models: &Models,
        dir: &Path,
        view: StreamConfig,
        cheats: bool,
    ) -> Result<(Self, VoxelGame), String> {
        Self::open_packs(models, dir, view, cheats, CustomPacks::default())
    }

    /// 同 [`Self::open_with`]，另外装配 `custom` 里的包。
    pub fn open_packs(
        models: &Models,
        dir: &Path,
        view: StreamConfig,
        cheats: bool,
        custom: CustomPacks,
    ) -> Result<(Self, VoxelGame), String> {
        let meta = mw_save::read_world_meta(dir).map_err(|e| e.to_string())?;
        let floor = meta.spawn.ok_or("world has no spawn point")?;
        let [x, y, z] = floor.map(|v| v as Coord);
        let near = [-1, 0, 2].map(|dy| BlockPos::new(x, y + dy, z).chunk());
        let grants =
            AuthorityGrants::for_owner(&TICKET, "me", near.into()).map_err(|e| format!("{e:#}"))?;
        view::set_host(&grants, cheats, &view);
        let mut config = AuthorityConfig::from_saved(dir, grants);
        config.server_packs = custom.server;
        let virtual_tick_ms = u64::from(config.tick_ms);
        let auth = AuthorityService::open(config).map_err(|e| format!("{e:#}"))?;
        let packs = auth.requirements().clone();
        let (source, wanted) = RemoteChunkSource::pair();
        let game = VoxelGame::open_remote(
            models,
            source.clone(),
            Vec3::ZERO,
            view,
            mw_play::pack_config_from_requirements_with(&packs, custom.client)?,
        )?;
        let config = LocalConfig {
            service: auth.clone(),
            ticket: TICKET,
            expected_packs: packs,
        };
        let session = NetSession::connect_local(config, game.registry_arc(), source, wanted);
        let headless = Self {
            auth,
            session,
            pending: BTreeMap::new(),
            chest: None,
            chest_replies: Vec::new(),
            machine: None,
            replaced: Vec::new(),
            machine_failed: Default::default(),
            outcomes: BTreeMap::new(),
            died: None,
            lost: None,
            inventory: None,
            virtual_tick_ms,
            inventories: 0,
            beds: 0,
            corrections: 0,
            vault: None,
            told: Vec::new(),
            replies: Vec::new(),
            waypoints: None,
            chest_wait: 0,
            chest_asked: Vec::new(),
        };
        Ok((headless, game))
    }
}
