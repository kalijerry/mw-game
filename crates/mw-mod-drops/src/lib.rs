//! 世界掉落物物理、合并与拾取接线模块。
//!
//! 仅依赖 `mw-runtime`、`mw-drops` 与 `mw-items`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 管理掉落物生成与撒落、重力沉降与同种堆叠合并、按编号拾取、`DropCollected` 事件发布、只读快照与二进制持久化。
//!
//! v2 领域契约：
//! - [`DropsRead`]：只读视图（`near`、`get`、`rev`），宿主实现，[`DropsSystem`] 自带一份。
//! - [`DropsDomain`]：实现 [`mw_runtime::action::Domain`]，意图见 [`Intent`]（`Spawn`、`Take`）。
//! - [`DropsStage`]：绝对写入的暂存差量；[`commit`] 对已核对的修订不可失败，编号按到达顺序确定。
//! - 地形与流速由宿主经 [`DropsSystem::with_field`] 提供，堆叠上限取自 [`DropsSystem::with_items`]
//!   接入的物品表；未接入时退回 [`FlatGround`] 与固定上限。
//! - 掉落编号从 1 起，`Place::Ground(0)` 专指“新建”。状态域 `base:drops` 为 v2，v1 读入时迁移。
//!
//! 文本命令 `spawn`、`scatter`、`collect` 与 `DropsSystem::{spawn, scatter, collect}`
//! 已弃用，保留到单机切换到结构化意图为止。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod commands;
mod commit;
mod domain;
mod field;
mod host;
mod intent;
mod stage;
mod state;
mod system;
mod terrain;
mod view;
mod wire;

use mw_runtime::{BuildError, Builder, Module};

pub use commit::commit;
pub use domain::{DropsDomain, MAX_STACKS};
pub use field::FlatGround;
pub use intent::{Intent, Plan};
pub use mw_drops::{Field, ItemDrop};
pub use stage::{DropsStage, NewDrop};
pub use system::{DropCollected, DropView, DropsSnapshot, DropsSystem};
pub use view::DropsRead;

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

/// 仅在旧档首次由独立宿主接管时使用，保留原有堆号、下一编号、年龄和拾取冷却。
pub struct ImportedDrops(pub Vec<u8>);
impl Module for ImportedDrops {
    fn id(&self) -> &'static str {
        DROPS_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let mut drops = DropsSystem::empty();
        drops.load_legacy(&self.0).map_err(BuildError::Invalid)?;
        install(b, drops)
    }
}
fn install(b: &mut Builder, drops: DropsSystem) -> Result<(), BuildError> {
    b.registry().kind("entity");
    b.registry().ids("entity", ["base:item_drop".into()])?;
    b.system(drops)
}
