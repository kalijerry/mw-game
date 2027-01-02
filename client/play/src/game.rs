//! 游戏局主体：装配底座、可选玩法包、地形流与玩家状态。

mod loading;

pub use loading::LoadingReadiness;
use mw_world::{BlockAccess, BlockId, BlockPos, Registry};

use crate::admin::Admin;
use crate::blocks::Hotbar;
use crate::dimension::{DimensionInstance, DimensionTable};
use crate::life::Life;
pub use crate::output::FrameOutput;
use crate::survival::{Bindings, Survival};
use mw_player::FrameInput;
use mw_player::Player;
use mw_scene::voxel::{models::Models, slots::TextureSlots};
use std::sync::Arc;

/// 一局可玩体素世界的宿主。不装工厂或库网时仍可作为完整方块沙盒运行。
pub struct VoxelGame {
    pub(crate) horizon_changes: Option<crate::far_terrain::Changes>,
    pub(crate) city_horizon: Option<std::path::PathBuf>,
    pub(crate) remote_edits: Option<crate::remote::Edits>,
    pub(crate) vehicles: crate::vehicles::Vehicles,
    /// 活动维度的实例；其余维度停放在 `dims` 里。
    pub(crate) dim: DimensionInstance,
    pub(crate) dims: DimensionTable,
    pub(crate) registry: Arc<Registry>,
    /// 本局启动时冻结的只读物理注册表（与独服同源）。
    pub(crate) physics: Arc<mw_physics::PhysicsRegistry>,
    /// 本局统一维度重力表（与独服同源，未登记维度回退主世界重力）。
    pub(crate) gravity: mw_physics::GravityTable,
    /// 本局权威受力请求队列与目标验权表。
    pub(crate) forces: crate::physics_forces::ForceHost,
    pub(crate) player: Player,
    pub(crate) hotbar: Hotbar,
    pub(crate) slots: Arc<TextureSlots>,
    pub(crate) models: Models,
    pub(crate) remote_life: Option<crate::remote_life::RemoteLife>,
    pub(crate) simulation_distance: Option<u32>,
    pub(crate) remote_sim_cap: Option<u32>,
    pub(crate) look: crate::look_extra::LookRegistry,
    pub(crate) bindings: Bindings,
    /// 单机停留留存会话计时器（仅存内存，切世界重置）。
    pub(crate) dwell: mw_world::DwellTracker,
    /// 世界类型：读档取存档里的，新开取传入的。
    pub profile: mw_runtime::profile::WorldProfile,
    /// 出生点搜索和模拟任务共享的本局调度资源。
    #[cfg(feature = "factory")]
    pub(crate) industry_pool: Option<mw_runtime::SimPool>,
    pub(crate) workers: mw_runtime::WorldWorkers,
    pub(crate) admin: Admin,
    pub(crate) life: Life,
    pub(crate) omni_carried: bool,
    pub(crate) omni_cushion: mw_omni::Cushion,
    pub(crate) cartography: crate::cartography::ClientCartography,
    pub(crate) utility: crate::utility::UtilityState, // 实用方块的本机临时状态
    pub(crate) env: crate::environment::EnvState,
    pub(crate) times: crate::step_times::StepTimes,
    pub(crate) attack_cooldown_ms: u64,
    /// 手里拿着的东西的键，画自己的身体时用。
    pub(crate) in_hand: Option<String>,
    pub(crate) in_off: Option<String>,
    /// 四槽穿戴盔甲的键（带 `base:`），画自己第三人称时用。
    pub(crate) worn_armor: [Option<String>; 4],
    /// 镜头不随载具倾斜。
    pub(crate) level_view: bool,
    /// 关掉「看得见的生产」的新增画面，见 [`VoxelGame::set_visible_production`]。
    #[cfg(feature = "factory")]
    pub(crate) hide_production: bool,
    pub(crate) hive_bees: crate::hive_bees::HiveBees,
    #[cfg(feature = "factory")]
    pub(crate) copied_recipe: Option<(Option<u32>, u16)>, // 扳手复制的配方（`None` 是自动）与各面进出
    #[cfg(feature = "factory")]
    pub(crate) copied_crafter: Option<(String, bool)>, // 扳手复制的合成器配方标识与按信号做法
    #[cfg_attr(not(feature = "factory"), allow(dead_code))]
    pub(crate) swept: Option<mw_world::BlockPos>, // 按住右键时上一格做过的位置
    pub(crate) build: crate::build_tool::BuildTool,
    pub(crate) build_assist: crate::build_qol::BuildAssist,
    pub(crate) sculpt: mw_sculpt::SculptSession,
    pub(crate) sculpt_allowed: bool,
    pub(crate) sculpt_attack_was_held: bool,
    /// 联机笔刷的 `//brushat` 参数。
    pub(crate) sculpt_brush_line: Option<String>,
    pub(crate) chip_clip: crate::chip::ChipClip,
    /// 当前会话已解析的确定性玩法包装配计划。
    pub(crate) pack_plan: mw_runtime::PackPlan,
    /// 从当前生效装配计划导出的权威必需玩法包清单。
    pub(crate) pack_requirements: mw_runtime::PackRequirements,
    /// Tile slots by block name, built the first time a drop is drawn.
    pub(crate) feed: crate::world_feed::WorldFeed,
    pub(crate) block_tiles: std::sync::OnceLock<std::collections::HashMap<String, [u16; 6]>>,
    pub(crate) fx: crate::fx_events::FxState,
    pub(crate) chain: crate::actions::chain::ChainState,
    pub(crate) edition: mw_packs::Edition,
    /// 这个世界钉选的生成器版本与预设。
    pub(crate) generator: mw_worldgen::versioning::GeneratorPin,
    /// 从权威服务端同步的底座四幕主线只读 HUD 状态。
    pub(crate) mainline: crate::mainline_hud::MainlineHudState,
    /// 从权威服务端或单机宿主同步的废城探险只读 HUD 状态。
    pub(crate) expedition: crate::expedition_hud::ExpeditionHudState,
    /// 从权威服务端或单机宿主同步的魔法玩法包只读 HUD 状态。
    pub(crate) magic: crate::magic_hud::MagicHudState,
    /// 从权威服务端或单机宿主同步的农牧生态只读 HUD 状态。
    pub(crate) bio: crate::bio_hud::BioHudState,
}

impl VoxelGame {
    /// 当前启用的运行时模块与已挂载玩法包标识列表（已排序，不含已停用模块）。
    pub fn enabled_modules(&self) -> Vec<String> {
        let mut modules = Vec::new();
        for pack in &self.dim.simulation.state().packs {
            let id = pack.id().to_owned();
            if !modules.contains(&id) {
                modules.push(id);
            }
        }
        modules.sort();
        modules
    }

    /// 世界里一格的方块，区块未加载时为 `None`。
    pub fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.dim.streamer.world().block(p)
    }

    /// 改一格方块。玩家挖放之外的写入（机器、命令等）走这里，和玩家编辑一样会存档。
    pub fn set_block(&mut self, p: BlockPos, id: BlockId) -> Option<BlockId> {
        let old = self
            .dim
            .streamer
            .world_mut()
            .set_block_with(p, id, &*self.registry)?;
        // 确认预测的快照可能和本地完全一样。预测和撤销时就刷新驾驶碰撞。
        if old != id {
            self.ground_edited(p);
        }
        Some(old)
    }

    /// 只读访问方块注册表。
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// 推进一帧，不带背包：快捷栏是固定的方块表，放置不消耗，拆除没有掉落。
    pub fn frame(&mut self, input: &FrameInput, dt: f32) -> FrameOutput {
        self.prune_motions();
        self.step(input, dt, None).0
    }

    /// 推进一帧，按生存规则使用 `survival` 借来的背包。
    pub fn frame_with(
        &mut self,
        input: &FrameInput,
        dt: f32,
        survival: &mut Survival<'_>,
    ) -> FrameOutput {
        self.prune_motions();
        self.step(input, dt, Some(&mut *survival)).0
    }
}
