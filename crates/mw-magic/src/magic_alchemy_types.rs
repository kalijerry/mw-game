//! 自动化注魔/炼金多方块的配方、批次、阶段、错误与只读视图类型。
//!
//! 这些类型独立于状态机推进逻辑，便于界面展示、联机快照同步与模块复用。

use crate::essence::Spectrum;
use crate::infusion::MAX_SIDE;
use crate::magic_alchemy_stability::MultiblockStability;

/// 自动化炼金/注魔多方块配方。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlchemyRecipe {
    /// 配方标识。
    pub id: String,
    /// 中心底座材料键。
    pub main_item: String,
    /// 8 个副底座目标材料键。
    pub side: [Option<String>; MAX_SIDE],
    /// 所需谐质清单。
    pub essence_need: Spectrum,
    /// 配方要求稳定度。
    pub required_stability: i32,
    /// 投料与谐质齐备后的加工时长（游戏毫秒）。
    pub process_ms: u64,
    /// 主产物键。
    pub output_item: String,
    /// 主产物数量。
    pub output_count: u32,
    /// 可选副产物（键, 数量）。
    pub byproduct: Option<(String, u32)>,
}

/// 待回收成品与副产批次。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutputBatch {
    /// 产物与副产清单。
    pub items: Vec<(String, u32)>,
}

impl OutputBatch {
    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// 中止后待回收的投入物品与已吸入谐质。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RollbackBatch {
    /// 已投入并退回的物品清单。
    pub items: Vec<(String, u32)>,
    /// 已吸入并退回的谐质。
    pub essence: Spectrum,
}

impl RollbackBatch {
    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.essence.is_empty()
    }
}

/// 多方块中止原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbortReason {
    /// 启动或转入加工时阵型处于危急失稳。
    CriticalInstability,
    /// 加工期间稳定器掉电或阵型恶化导致危急失稳。
    StabilityDropped,
    /// 外部主动取消。
    ManualCancel,
}

/// 多方块状态机阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MultiblockPhase {
    /// 空闲，可接收新配方。
    Idle,
    /// 自动投料与吸取谐质中。
    Loading,
    /// 加工进行中，记录已推进的游戏毫秒数。
    Processing {
        /// 已推进的游戏毫秒数。
        elapsed_ms: u64,
    },
    /// 加工完成，成品与副产待回收。
    Completed,
    /// 已中止，投入物与谐质待回收。
    Aborted {
        /// 中止原因。
        reason: AbortReason,
    },
}

/// 单件自动投料结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedResult {
    /// 已放入中心底座。
    Main,
    /// 已放入对应副底座（序号 1..=8）。
    Side(usize),
    /// 当前不需要该物品，拒绝接收。
    Rejected,
}

/// 状态机操作错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MultiblockError {
    /// 当前仍有未结束或未回收的作业。
    Busy,
    /// 初始阵型危急失稳，拒绝开工。
    CriticalInstability(MultiblockStability),
    /// 当前阶段不支持该操作。
    NotActive,
}

/// 面向界面与联机同步的只读状态快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiblockView {
    /// 当前阶段。
    pub phase: MultiblockPhase,
    /// 当前配方标识（空闲时为 `None`）。
    pub recipe_id: Option<String>,
    /// 当前稳定度评估（空闲时为 `None`）。
    pub stability: Option<MultiblockStability>,
    /// 已推进时长（毫秒）。
    pub elapsed_ms: u64,
    /// 总加工时长（毫秒）。
    pub total_ms: u64,
    /// 仍缺少的谐质。
    pub missing_essence: Spectrum,
    /// 是否有成品/副产待回收。
    pub has_output: bool,
    /// 是否有回滚物品/谐质待回收。
    pub has_rollback: bool,
}
