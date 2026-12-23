//! BOM 自底向上一键连锁合成纯确定性规划器：拓扑步骤生成、槽位级空间预检与自动分批。
//!
//! 本模块为 100% 确定性纯规则，全部映射采用 `BTreeMap`/`BTreeSet`，
//! 不读取墙钟、不启动线程、不修改背包或容器状态。

mod chunk;
mod error;
mod plan;
mod preflight;
mod slots;
#[cfg(test)]
mod tests;
mod tool_sim;

use std::collections::BTreeMap;

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

use crate::bom::ProcessKind;

pub use error::PreflightError;
pub use plan::{plan_chain_group, plan_chain_recipe, plan_chain_targets};
pub use preflight::{simulate_chain_spec, SimulatedChain};

/// 单次连锁合成允许的最大拓扑步骤数。
pub const MAX_CHAIN_STEPS: usize = 64;

/// 单次连锁合成允许的最大累计合成次数。
pub const MAX_TOTAL_RUNS: u32 = 4096;

/// 单次连锁合成最多检查的候选邻近容器数。
pub const MAX_CHAIN_CONTAINERS: usize = 8;

/// 配方标识最大字节数，防止恶意超长载荷。
pub const MAX_RECIPE_ID_BYTES: usize = 128;

/// 一键连锁合成的触发模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChainModeKind {
    /// 点击或 `Shift+C`：执行 1×（或配方组目标数）。
    Once,
    /// `Shift+点击`：受原料、工具耐久与峰值槽位共同封顶的最大可执行批数。
    MaxExecutable,
    /// `Ctrl+点击`：仅补齐到目标数所需的差额。
    CraftMissing,
}

/// 当前合成工位能力等级。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkstationTier {
    /// 随身 2×2 手工合成，仅允许 `station == "hand"`。
    Hand2x2,
    /// 3×3 工作台，允许 `"hand"` 与 `"workbench"`。
    Workbench3x3,
}

impl WorkstationTier {
    /// 由合成格边长（2 或 3）推导工位能力等级。
    pub const fn from_dim(dim: u8) -> Option<Self> {
        match dim {
            2 => Some(Self::Hand2x2),
            3 => Some(Self::Workbench3x3),
            _ => None,
        }
    }

    /// 对应的合成格边长（2 或 3）。
    pub const fn dim(self) -> u8 {
        match self {
            Self::Hand2x2 => 2,
            Self::Workbench3x3 => 3,
        }
    }

    /// 判定给定工位标识是否在当前等级允许直接执行。
    pub fn allows_station(self, station: &str) -> bool {
        match self {
            Self::Hand2x2 => station == "hand",
            Self::Workbench3x3 => station == "hand" || station == "workbench",
        }
    }
}

/// 单条拓扑有序的连锁合成步骤。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftStep {
    /// 配方稳定标识。
    pub recipe_id: String,
    /// 本步执行次数（至少 1）。
    pub runs: u32,
}

/// 协议载荷中使用的步骤规格类型别名。
pub type ChainStepSpec = CraftStep;

/// 跨单机与联机协议的原子连锁合成请求载荷（严格使用稳定键名，不含运行期 `ItemId`）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainCraftSpec {
    /// 合成格边长（2 随身 / 3 工作台）。
    pub dim: u8,
    /// 自底向上拓扑有序步骤列表（至多 64 步）。
    pub steps: Vec<ChainStepSpec>,
    /// 候选邻近/打开容器世界坐标列表（至多 8 个）。
    pub containers: Vec<[Coord; 3]>,
    /// 是否复用背包与容器中已有的中间产物。
    pub reuse_held: bool,
}

/// 工艺链中被非手工/工作台工位（熔炉、设备或存储网络）阻断的步骤说明。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockedMachineStep {
    /// 目标产物稳定键。
    pub item_key: String,
    /// 对应配方稳定标识（若存在）。
    pub recipe_id: Option<String>,
    /// 所需工位标识。
    pub station: String,
    /// 工位类别标记。
    pub process_kind: ProcessKind,
    /// 预计需加工次数。
    pub runs: u32,
}

/// 槽位级空间预检与自动分批求解结果。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpacePreflight {
    /// 整条计划执行期间相对于初始态额外占用的峰值空位数。
    pub peak_slots_needed: usize,
    /// 执行前背包与行囊可用空槽总数。
    pub free_slots: usize,
    /// 自动分批后的安全子计划序列（未拆批时含 1 项）。
    pub chunks: Vec<Vec<CraftStep>>,
    /// 本次原子事务可安全执行的批次数。
    pub executed_batches: u32,
    /// 若受空间或步数上限未能一次做完，剩余可继续执行的批次数。
    pub remaining_batches: u32,
    /// 预计消耗的外部原料总量（按稳定物品键排序）。
    pub raw_consumed: BTreeMap<String, u32>,
    /// 预计净入包的成品与余料总量（按稳定物品键排序）。
    pub net_outputs: BTreeMap<String, u32>,
    /// 预计回流的容器返还物总量（按稳定物品键排序）。
    pub remainders: BTreeMap<String, u32>,
    /// 预计消耗的耐久工具点数（按工具键排序）。
    pub tool_wear: BTreeMap<String, u32>,
}

/// 完整的自底向上连锁合成计划。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftPlan {
    /// 执行时的工位等级。
    pub tier: WorkstationTier,
    /// 触发模式。
    pub mode: ChainModeKind,
    /// 可立即在单次原子事务中执行的叶到根步骤序列。
    pub steps: Vec<CraftStep>,
    /// 被熔炉或设备工位阻断、留待加工或后续派单的步骤列表。
    pub blocked_machine_steps: Vec<BlockedMachineStep>,
    /// 精确槽位级空间预检与自动分批摘要。
    pub preflight: SpacePreflight,
    /// 是否启用了“复用已有中间产物”。
    pub reuse_held: bool,
}

impl CraftPlan {
    /// 转为跨单机/联机协议使用的稳定键名请求载荷。
    pub fn to_spec(&self, mut containers: Vec<[Coord; 3]>) -> ChainCraftSpec {
        containers.truncate(MAX_CHAIN_CONTAINERS);
        ChainCraftSpec {
            dim: self.tier.dim(),
            steps: self.steps.clone(),
            containers,
            reuse_held: self.reuse_held,
        }
    }
}
