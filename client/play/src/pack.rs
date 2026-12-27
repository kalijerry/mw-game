//! 玩法包扩展入口：允许宿主在纯沙盒之上装配空包或自定义包，并在运行期卸载。

use crate::look_extra::LookLine;
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_runtime::ActorSpec;
use mw_world::{BlockPos, Registry, World};
mod enabled_ids;

/// 玩法包向底座登记的生物种类描述（不含 GPU 类型）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorTypeReg {
    /// 全局唯一的生物种类名称，例如 `base:animal_dairy`。
    pub kind: &'static str,
    /// 碰撞占位、被动游走速度与卸载留存策略。
    pub spec: ActorSpec,
    /// 用于绘制占位盒子的方块名称（缺省回退底座默认方块）。
    pub tile_block: &'static str,
}

/// 宿主可挂载到 [`crate::VoxelGame`] 的通用玩法包接口。所有钩子默认无副作用。
///
/// 联机局只用到注册与读模型：登记方块、物品与生物种类，声明物理，以及准星与生物的只读信息。
pub trait GameplayPack: Send + 'static {
    /// 包的稳定唯一标识，用于卸载与日志区分。
    fn id(&self) -> &'static str;

    /// 可选：返回静态清单以纳入确定性依赖排序、存档包记录与联机核对。
    fn manifest(&self) -> Option<mw_runtime::PackManifest> {
        None
    }

    /// 在方块注册表装配阶段追加本包方块。
    fn register_blocks(&self, _registry: &mut Registry) -> Result<(), String> {
        Ok(())
    }

    /// 在物品与配方目录构建前追加本包条目。
    fn register_items(&self, _catalog: &mut Catalog) -> Result<(), DataError> {
        Ok(())
    }

    /// 在生物种类注册表冻结前声明本包新增的生物种类。
    fn register_actors(&self) -> Vec<ActorTypeReg> {
        Vec::new()
    }

    /// 可选：声明本包新增的物理材质、方块材质绑定与配对覆盖。
    fn physics(&self) -> mw_packs::PackPhysics {
        mw_packs::PackPhysics::default()
    }

    /// 准星看着方块时的只读附加信息行。
    fn look_block(
        &self,
        _pos: BlockPos,
        _block_id: &str,
        _world: &World,
        _registry: &Registry,
        _items: &ItemRegistry,
    ) -> Vec<LookLine> {
        Vec::new()
    }

    /// 这只生物是不是倒下了，画面据此让它趴着。
    fn actor_down(&self, _actor_id: u64, _now_ms: u64) -> bool {
        false
    }

    /// 准星看着生物时的只读附加信息行。
    fn look_actor(&self, _id: u64, _k: &str, _w: &World, _i: &ItemRegistry) -> Vec<LookLine> {
        Vec::new()
    }
    /// 若该生物是精英敌怪，返回轻量战斗 HUD 血条快照。
    fn combat_elite_target(
        &self,
        _id: u64,
        _k: &str,
    ) -> Option<crate::combat_hud::EliteTargetView> {
        None
    }
    /// 返回战斗玩法包中指定玩家的护盾状态 `(当前, 上限, 举盾中, 需松开)`。
    fn combat_shield_status(&self, _player: u64, _now_ms: u64) -> Option<(u32, u32, bool, bool)> {
        None
    }
    /// 返回当前活跃的防线试炼波次或首领阶段快照。
    fn combat_trial_hud(&self, _now_ms: u64) -> Option<crate::combat_hud::TrialHudPhase> {
        None
    }
    /// 返回已通关的战斗试炼结算摘要（供宿主按 `run_id` 幂等弹窗）。
    fn combat_victory_summary(&self) -> Option<crate::combat_hud::CombatVictorySummary> {
        None
    }
}

/// 开局时要启用的内置玩法包开关与外部玩法包列表。
pub struct PackConfig {
    /// 是否启用工厂玩法包（编译期须开启 `factory` 特性）。
    pub enable_factory: bool,
    /// 是否启用库网玩法包（编译期须开启 `vault` 特性，且隐含工厂包材料）。
    pub enable_vault: bool,
    /// 是否启用农耕玩法包（编译期须开启 `farm` 特性）。
    pub enable_farm: bool,
    /// 是否启用畜牧玩法包（编译期须开启 `husbandry` 特性）。
    pub enable_husbandry: bool,
    /// 是否启用战斗玩法包（编译期须开启 `combat` 特性）。
    pub enable_combat: bool,
    /// 是否在清单里带上路标包。路标没有单机玩法包实例（桌面叠加界面直接持有路标域），
    /// 这个开关只让包清单与服务端一致，联机握手要求清单逐项相同。
    pub enable_waypoints: bool,
    /// 是否在清单里带上领地包。领地没有单机玩法包实例（桌面叠加界面直接持有领地域），
    /// 这个开关只让包清单与服务端一致，联机握手要求清单逐项相同。
    pub enable_claims: bool,
    /// 是否在清单里带上饮食包（单机由核心生命与厨房模块直接持有，开关用于与服务端清单一致）。
    pub enable_diet: bool,
    /// 是否在清单里带上勘测包（经 `mw-packs::survey` 接入，开关用于与服务端清单一致）。
    pub enable_survey: bool,
    /// 本局是完整版还是轻量版；联机局取自服务端下发的清单。
    pub edition: mw_packs::Edition,
    /// 宿主额外挂载的玩法包。有清单的按依赖计划执行，无清单的随后按传入顺序执行。
    pub packs: Vec<Box<dyn GameplayPack>>,
}

// 默认特性下内置开关为 true，不能直接 derive Default。
#[allow(clippy::derivable_impls)]
impl Default for PackConfig {
    fn default() -> Self {
        Self {
            enable_factory: cfg!(feature = "factory"),
            enable_vault: cfg!(feature = "vault"),
            enable_farm: cfg!(feature = "farm"),
            enable_husbandry: cfg!(feature = "husbandry"),
            enable_combat: cfg!(feature = "combat"),
            enable_waypoints: true,
            enable_claims: true,
            enable_diet: true,
            enable_survey: true,
            edition: Default::default(),
            packs: Vec::new(),
        }
    }
}
