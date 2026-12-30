//! 生产设备的停滞原因分类、优先级排序与报告汇总。

use mw_genome::EnvMiss;
/// 生产设备停滞或产量封顶的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StallReason {
    /// 缺少可用个体或设备档案。
    NoIndividual,
    /// 供电不足。
    Power {
        /// 当前可用功率，单位为瓦。
        have: u32,
        /// 设备所需功率，单位为瓦。
        need: u32,
    },
    /// 电压过高导致停机。
    Overvolt,
    /// 场地环境不满足要求，列出缺失项。
    Env(Vec<EnvMiss>),
    /// 物料或补给不足。
    Supply {
        /// 缺少的物料标识。
        item: String,
        /// 缺少的数量。
        missing: u32,
    },
    /// 输出空间不足。
    Space {
        /// 空间受限的物料标识。
        item: String,
        /// 缺少的容量。
        missing: u32,
    },
    /// 产出达到上限并被丢弃（不阻塞继续运行）。
    Capped {
        /// 受限的物料标识。
        item: String,
        /// 被丢弃的数量。
        discarded: u64,
    },
}
impl StallReason {
    /// 返回停滞原因的展示优先级（数值越小越优先）。
    pub fn rank(&self) -> u8 {
        match self {
            Self::NoIndividual => 1,
            Self::Power { .. } | Self::Overvolt => 2,
            Self::Env(_) => 3,
            Self::Supply { .. } => 4,
            Self::Space { .. } => 5,
            Self::Capped { .. } => 6,
        }
    }
    /// 判断该原因是否阻塞设备继续运行（`Capped` 为 `false`）。
    pub fn blocks(&self) -> bool {
        self.rank() < 6
    }
}

/// 按优先级排序的停滞原因报告。
///
/// 接线层将缺失个体或档案映射为 `NoIndividual`，气候不符映射为 `Env`，
/// 干土与缺少基质或食物映射为 `Supply`，并与其他生产设备共用 `Power` 和 `Space`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StallReport(Vec<StallReason>);
impl StallReport {
    /// 按优先级对停滞原因排序并构造报告。
    pub fn new(mut v: Vec<StallReason>) -> Self {
        v.sort_by_key(StallReason::rank);
        Self(v)
    }
    /// 返回最高优先级的停滞原因。
    pub fn primary(&self) -> Option<&StallReason> {
        self.0.first()
    }
    /// 返回按优先级排序的全部原因切片。
    pub fn all(&self) -> &[StallReason] {
        &self.0
    }
    /// 若存在任何阻塞原因则返回 `true`，表示无法给出预计完成时间。
    pub fn eta_empty(&self) -> bool {
        self.0.iter().any(StallReason::blocks)
    }
}
