//! 世界掉落物物理、合并与拾取接线模块。
//!
//! 仅依赖 `mw-runtime`、`mw-drops` 与 `mw-items`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 管理掉落物生成与撒落、重力沉降与同种堆叠合并、拾取、`DropCollected` 事件发布、只读快照与二进制持久化。
//!
//! ## 公开项清单
//! - 清单与标识：[`MANIFEST`]、[`DROPS_ID`]
//! - 模块入口：[`DropsModule`]、[`HostDrops`]、[`SpaceResolver`]、[`SimGate`]
//! - 状态域与动作接口：[`DropsSystem`]、[`DropsDomain`]、[`DropsRead`]、[`DropStack`]、[`DropsStage`]、[`Spawned`]、[`Intent`]、[`Plan`]、[`commit`]、[`commit_as`]
//! - 只读快照与事件：[`DropsSnapshot`]、[`DropView`]、[`DropCollected`]、[`DropMerged`]、[`DropMotionState`]
//! - 复用规则库类型与常量：[`CellBox`]、[`DropEnv`]、[`DropLocation`]、[`Field`]、[`FrameSample`]、[`ItemDrop`]、[`MaterialDef`]、[`MaterialId`]、[`DEFAULT_DIM`]、[`DEFAULT_FRAME`]、[`RADIUS`]、[`FLAG_ON_GROUND`]、[`FLAG_IN_FLUID`]、[`FLAG_BOUNCED`]、[`FLAG_SLEEPING`]、[`FLAG_MERGED`]、[`outside_vehicle_bounds`]、[`release_to_outer_vel`]
//!
//! v2 接口（动作契约 B4）：
//! - [`DropsDomain`] 实现 `mw_runtime::action::Domain`，意图见 [`Intent`]：`Spawn`、`Scatter`、`Take { id, max }`。
//!   拾取按掉落编号，不再按坐标半径吞食；距离与背包容量由编排层核对。
//! - [`DropsRead`] 是宿主实现的只读视图，物品以稳定键加完整附加数据表示；[`DropsStage`] 是绝对写入的差量，
//!   [`commit`] 对已核对的修订不可失败。
//! - 地形与水流由宿主经 [`DropsSystem::with_field`] 提供，堆叠上限取自 [`DropsSystem::with_items`] 接入的物品表。
//! - 接入物品表的系统存 `base:drops` v4（稳定键），也能读未接入时写的 v1。位置都是双精度。
//! - 旧文本命令 `spawn/scatter/collect` 保留，待单机切换完成后删除。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod codec_keyed;
mod commands;
mod commit;
mod domain;
mod events;
mod intent;
mod items;
mod motion;
mod snapshot;
mod space;
mod stage;
mod state;
mod system;
mod terrain;
mod view;
mod wire;

use mw_runtime::{BuildError, Builder, Module};

pub use commit::{commit, commit_as};
pub use domain::DropsDomain;
pub use intent::{Intent, Plan};
pub use motion::SimGate;
pub use mw_drops::{
    outside_vehicle_bounds, release_to_outer_vel, CellBox, DropEnv, DropLocation, DropMerged,
    DropMotionState, Field, FrameSample, ItemDrop, MaterialDef, MaterialId, DEFAULT_DIM,
    DEFAULT_FRAME, FLAG_BOUNCED, FLAG_IN_FLUID, FLAG_MERGED, FLAG_ON_GROUND, FLAG_SLEEPING, RADIUS,
};
pub use snapshot::{DropCollected, DropView, DropsSnapshot};
pub use space::{HostDrops, SpaceResolver};
pub use stage::{DropsStage, Spawned};
pub use system::DropsSystem;
pub use view::{DropStack, DropsRead};

/// 世界掉落物模块与系统共用的稳定标识。
pub const DROPS_ID: &str = "base:drops";

/// 将世界掉落物物理、合并与拾取系统接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct DropsModule;

impl Module for DropsModule {
    fn id(&self) -> &'static str {
        DROPS_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        install(b, DropsSystem::empty())
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "drops",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["drops"],
    domains: &[DROPS_ID],
};

pub(crate) fn install(b: &mut Builder, drops: DropsSystem) -> Result<(), BuildError> {
    b.registry().kind("entity");
    b.registry().ids("entity", ["base:item_drop".into()])?;
    b.system(drops)
}
