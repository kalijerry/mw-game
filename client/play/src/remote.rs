//! 远程联机模式入口：跳过本地存档与地形生成，注入外部区块来源与远端权威更新。

mod armor;
mod attack;
mod bag;
mod base_farming;
pub(crate) mod boat;
mod bucket;
#[cfg(feature = "factory")]
mod build;
pub(crate) mod by_id;
mod casting;
mod chest;
pub(crate) mod crew;
pub(crate) mod custom;
mod dimension;
mod drawer;
mod edits;
mod enchant;
#[cfg(feature = "farm")]
mod farm;
mod fire;
mod furnace;
mod hive;
mod inv;
mod jukebox;
mod mainline;
mod mine;
mod omni;
mod open;
pub(crate) mod parked;
mod wand;
mod warp_pearl;
mod wear;
#[cfg(feature = "vault")]
pub(crate) use open::WindowAsk;
mod place;
#[cfg(feature = "factory")]
mod quick;
#[cfg(all(test, feature = "factory"))]
mod realm_trophy_tests;
pub(crate) mod redo;
mod respawn;
mod spawn;
mod spawn_egg;
mod spectate;
mod tell;
mod uses;
mod village;

use crate::admin::Admin;
use crate::blocks::Hotbar;
use crate::dimension::{DimensionInstance, DimensionTable};
use crate::game::VoxelGame;
use crate::host::Host;
use crate::life::Life;
use crate::pack::PackConfig;
use crate::survival::Bindings;
pub(crate) use edits::Edits;
pub use edits::RemoteClick;
pub(crate) use enchant::remote_gear;
pub use enchant::RemoteEnchant;
use glam::Vec3;
pub use inv::{decode_server_inventory, RemoteCmd};
use mw_player::{Player, PlayerConfig};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{Chunk, ChunkPos, ChunkSource, Registry};
#[cfg(feature = "factory")]
pub(crate) use quick::crafter_item;
#[cfg(feature = "factory")]
pub use quick::{QuickCmd, QuickReply};
use std::sync::Arc;
pub use tell::Tell;

/// 一个区块里改了这么多格算成批改动。
const BULK_CELLS: usize = 9;

impl VoxelGame {
    /// 打开一局远程联机游戏：跳过本地存档与世界生成，使用外部提供的区块来源。
    pub fn open_remote(
        models: &Models,
        source: Arc<dyn ChunkSource + Send + Sync>,
        spawn: Vec3,
        cfg: StreamConfig,
        packs: PackConfig,
    ) -> Result<Self, String> {
        let budget = crate::game_budget::serial_budget(cfg.threads);
        Self::open_remote_with_budget(models, source, spawn, cfg, packs, budget)
    }

    /// 按本机区块预算接入远端，仅创建流式工作线程，模拟池由服务端独立分配。
    pub fn open_remote_with_budget(
        models: &Models,
        source: Arc<dyn ChunkSource + Send + Sync>,
        spawn: Vec3,
        mut cfg: StreamConfig,
        packs: PackConfig,
        budget: mw_runtime::ThreadBudget,
    ) -> Result<Self, String> {
        let (effective, pack_plan, pack_requirements) =
            crate::pack_manifest::prepare_pack_config(packs)?;
        let (registry, _palette, _terrain_end, custom_blocks) =
            crate::registry_setup::build_noting(
                models,
                effective.enable_factory,
                effective.enable_vault,
                &effective.packs,
            )?;
        let registry = Arc::new(registry);
        let hotbar = Hotbar::resolve(&*registry)?;
        let env = crate::environment::EnvState::open();
        let physics = Arc::new(crate::registry_setup::build_physics_with(
            &pack_plan,
            &effective.packs,
        )?);
        let player_cfg = PlayerConfig {
            physics: Arc::clone(&physics),
            ..PlayerConfig::default()
        };
        let player = Player::new(spawn, player_cfg);
        let slots = Arc::new(crate::tile_use::slots(&registry, models)?);
        let mapper = slots.clone();
        let profile = mw_runtime::profile::WorldProfile {
            packs: mw_pack_host::profile_packs(&pack_plan),
            ..Default::default()
        };
        let workers = mw_runtime::WorldWorkers::new(&profile, budget)?;
        cfg.threads = workers.budget().chunks;
        let mut edits = Edits::default();
        edits.custom = custom::Custom::gather(&effective.packs, custom_blocks);
        let edition = effective.edition;
        let host = Host::remote(&registry, effective)?;
        let dim = DimensionInstance::remote(
            &registry,
            host,
            source,
            cfg,
            Arc::new(move |id| mapper.slot(id)),
        )?;
        let bindings = Bindings::new(&*registry, &dim.simulation.state().base.items);
        Ok(Self {
            city_horizon: None,
            horizon_changes: None,
            remote_edits: Some(edits),
            vehicles: Default::default(),
            utility: Default::default(),
            dim,
            dims: DimensionTable::new(),
            registry,
            physics,
            gravity: mw_physics::GravityTable::default(),
            forces: Default::default(),
            player,
            hotbar,
            slots,
            models: models.clone(),
            remote_life: Some(Default::default()),
            simulation_distance: None,
            remote_sim_cap: None,
            look: Default::default(),
            bindings,
            dwell: mw_world::DwellTracker::new(0),
            profile,
            #[cfg(feature = "factory")]
            industry_pool: None,
            workers,
            admin: Admin::new(0, spawn.into()),
            life: Life::new(),
            omni_carried: false,
            omni_cushion: Default::default(),
            cartography: Default::default(),
            env,
            times: Default::default(),
            attack_cooldown_ms: 0,
            level_view: false,
            hive_bees: Default::default(),
            #[cfg(feature = "factory")]
            hide_production: std::env::var_os("MW_VISIBLE").is_some_and(|v| v == "0"),
            #[cfg(feature = "factory")]
            copied_recipe: None,
            #[cfg(feature = "factory")]
            copied_crafter: None,
            swept: None,
            build: Default::default(),
            build_assist: Default::default(),
            sculpt: Default::default(),
            sculpt_allowed: false,
            sculpt_attack_was_held: false,
            sculpt_brush_line: None,
            chip_clip: Default::default(),
            pack_plan,
            pack_requirements,
            feed: Default::default(),
            block_tiles: Default::default(),
            fx: Default::default(),
            chain: crate::actions::chain::ChainState::for_edition(edition),
            edition,
            generator: mw_worldgen::versioning::GeneratorPin::default(),
            mainline: Default::default(),
            expedition: Default::default(),
            magic: Default::default(),
            bio: Default::default(),
            in_hand: None,
            in_off: None,
            worn_armor: Default::default(),
        }
        .with_container_guards())
    }

    /// 应用远端权威区块快照：替换本地区块并触发重光照与网格重建，不标记为本地已修改。
    pub fn apply_remote_chunk(&mut self, pos: ChunkPos, mut chunk: Chunk) {
        if let Some(edits) = self.remote_edits.as_mut() {
            if let Some(changes) = &mut self.horizon_changes {
                changes.observe(
                    self.dims.active().as_str(),
                    pos,
                    &chunk,
                    edits.confirmed_edit(pos),
                );
            }
            self.dim.spaces.build_silhouettes.reconcile(
                pos,
                &chunk,
                &*self.registry,
                edits.confirmed_placements(pos),
            );
            edits.install(pos, &mut chunk);
        }
        // 载具进出会重取整个包围盒，掉落变化也会捎上地形。先核销预测再比内容，
        // 不能只看修订号。相同的方块无需重建光照、邻块网格和驾驶碰撞。
        let changes = self.remote_changes(pos, &chunk);
        if changes == Some(0) {
            self.dim.streamer.confirm_remote(pos);
            return;
        }
        self.dim.streamer.insert_remote(pos, chunk);
        self.ground_arrived(pos);
        if changes.is_some_and(|n| n >= BULK_CELLS) {
            self.dim.streamer.swap_together();
        }
    }

    /// 返回当前已加载的全部区块坐标快照。
    pub fn loaded_chunks(&self) -> Vec<ChunkPos> {
        self.dim.streamer.world().loaded().collect()
    }

    /// 克隆共享的方块注册表句柄，供联机解码层使用。
    pub fn registry_arc(&self) -> Arc<Registry> {
        self.registry.clone()
    }
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
mod aim_tests;
#[cfg(all(test, feature = "factory"))]
mod arrow_tests;
#[cfg(all(test, feature = "factory"))]
mod cover_tests;
#[cfg(test)]
mod far_tests;
#[cfg(test)]
mod hunger_tests;
#[cfg(test)]
mod inv_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod open_tests;
#[cfg(test)]
mod pick_tests;
#[cfg(test)]
mod place_tests;
#[cfg(test)]
mod respawn_tests;
#[cfg(test)]
mod rest_tests;
#[cfg(test)]
mod sculpt_tests;
#[cfg(test)]
mod uses_gate_tests;
#[cfg(test)]
mod uses_tests;
#[cfg(test)]
mod wear_tests;
