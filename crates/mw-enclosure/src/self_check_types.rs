//! 洁净室达标自检报告的数据类型定义。

use std::collections::BTreeSet;

use mw_world::BlockPos;

/// 污染源类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PollutionKind {
    /// 排气未接出或泄漏。
    ExhaustLeak,
    /// 室内混入易产尘的异类方块或设备。
    ForeignBlock,
    /// 门扇长期敞开引入外部微粒。
    UnsealedDoor,
    /// 其他持续产尘源。
    DustSource,
}

/// 单个污染源记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PollutionSource {
    /// 污染源所在的世界坐标（64 位）。
    pub pos: BlockPos,
    /// 污染源类别。
    pub kind: PollutionKind,
    /// 持续造成的洁净度扣减百分比（0..=100）。
    pub penalty_pct: u8,
    /// 面向玩家的简短说明。
    pub note: &'static str,
}

/// 建议玩家执行的修复动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RepairAction {
    /// 修补缺失或漏气的外壳格。
    SealLeak,
    /// 补齐缺失的密封门。
    InstallDoor,
    /// 关闭敞开的门。
    CloseDoor,
    /// 安装洁净室滤网。
    InstallFilter,
    /// 更换即将耗尽的滤网。
    ReplaceFilter,
    /// 恢复供电或补充供电功率。
    RestorePower,
    /// 移除或隔离室内污染源。
    RemovePollution,
    /// 空间过大，建议按隔断平面拆分成多间。
    PartitionRoom,
    /// 等待或加载缺失区块后重检。
    LoadChunks,
    /// 起点格被外壳占用，调整检测起点。
    FixSeed,
    /// 当前环境正常，无需修复。
    None,
}

/// 一条带可选定位坐标的修复提示。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairHint {
    /// 建议动作。
    pub action: RepairAction,
    /// 相关问题格坐标（64 位）；无单一坐标时为 `None`。
    pub target: Option<BlockPos>,
    /// 简短说明文案。
    pub summary: &'static str,
}

/// 洁净室综合状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanroomStatus {
    /// 各项指标全部达标，可正常开工。
    Ready,
    /// 外壳成形且基础条件可用，但存在轻微瑕疵或波动，建议尽快处理。
    Degraded,
    /// 关键条件未满足（漏气、断电、缺滤网或洁净度跌破容忍下限），无法达标。
    Failed,
}

/// 生成自检报告所需的环境快照输入。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanroomParams {
    /// 当前测得的洁净度百分比（0..=100）。
    pub current_cleanliness_pct: u8,
    /// 目标配方要求的洁净度百分比（0..=100）。
    pub target_cleanliness_pct: u8,
    /// 当前处于开启状态的门坐标（64 位）。
    pub open_doors: Vec<BlockPos>,
    /// 缺失待补装的门坐标（64 位）。
    pub missing_doors: Vec<BlockPos>,
    /// 是否已安装滤网。
    pub filter_present: bool,
    /// 滤网剩余寿命百分比（0..=100）。
    pub filter_life_pct: u8,
    /// 供电回路是否连通正常。
    pub power_supplied: bool,
    /// 当前可用功率（W）。
    pub power_available_w: u64,
    /// 洁净室所需功率（W）。
    pub power_required_w: u64,
    /// 当前探测到的污染源列表。
    pub pollution_sources: Vec<PollutionSource>,
}

impl Default for CleanroomParams {
    fn default() -> Self {
        Self {
            current_cleanliness_pct: 100,
            target_cleanliness_pct: 90,
            open_doors: Vec::new(),
            missing_doors: Vec::new(),
            filter_present: true,
            filter_life_pct: 100,
            power_supplied: true,
            power_available_w: 1000,
            power_required_w: 1000,
            pollution_sources: Vec::new(),
        }
    }
}

/// 洁净室达标自检报告。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanroomReport {
    /// 综合状态。
    pub status: CleanroomStatus,
    /// 当前洁净度百分比（0..=100）。
    pub cleanliness_pct: u8,
    /// 目标洁净度百分比（0..=100）。
    pub target_cleanliness_pct: u8,
    /// 预计由当前污染源与开门叠加产生的洁净度扣减百分比（0..=100）。
    pub projected_penalty_pct: u8,
    /// 漏气/缺口外壳坐标（64 位），已排序去重。
    pub leak_coords: Vec<BlockPos>,
    /// 当前开启的门坐标（64 位），已排序去重。
    pub open_door_coords: Vec<BlockPos>,
    /// 缺失待补的门坐标（64 位），已排序去重。
    pub missing_door_coords: Vec<BlockPos>,
    /// 是否已安装滤网。
    pub filter_present: bool,
    /// 滤网剩余寿命百分比（0..=100）。
    pub filter_life_pct: u8,
    /// 供电是否达标。
    pub power_ok: bool,
    /// 当前可用功率（W）。
    pub power_available_w: u64,
    /// 所需功率（W）。
    pub power_required_w: u64,
    /// 污染源列表，按坐标与类别排序。
    pub pollution_sources: Vec<PollutionSource>,
    /// 按优先级排列的修复建议列表。
    pub hints: Vec<RepairHint>,
}

impl CleanroomReport {
    /// 是否完全达标。
    pub fn is_compliant(&self) -> bool {
        self.status == CleanroomStatus::Ready
    }

    /// 汇总所有需要高亮定位的问题坐标（64 位），去重并按固定顺序返回。
    pub fn all_issue_coords(&self) -> Vec<BlockPos> {
        let mut set = BTreeSet::new();
        for &p in self
            .leak_coords
            .iter()
            .chain(&self.missing_door_coords)
            .chain(&self.open_door_coords)
        {
            set.insert(p);
        }
        for src in &self.pollution_sources {
            set.insert(src.pos);
        }
        set.into_iter().collect()
    }
}
