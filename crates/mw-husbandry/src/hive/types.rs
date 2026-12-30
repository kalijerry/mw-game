//! 蜂箱对外公开的数据类型、事件与环境交互接口。

use mw_genome::{EnvMiss, Genome, SiteView, Space};

/// 蜂箱内的在位蜂王及其配种雄蜂基因组。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queen {
    /// 蜂王自身基因组。
    pub genome: Genome,
    /// 配种雄蜂基因组。
    pub mate: Genome,
}

/// 蜂王换代时产生的新生蜂与消耗的突变液体。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Newborn {
    /// 新生公主蜂；开启循环模块并自动回装时为 `None`。
    pub princess: Option<Genome>,
    /// 新生雄蜂基因组列表。
    pub drones: Vec<Genome>,
    /// 育雏突变期间消耗的液体列表 `(液体 ID, 微份数)`。
    pub fluid_used: Vec<(String, u32)>,
}

/// 蜂箱无法继续运行的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stall {
    /// 未放入蜂王。
    NoQueen,
    /// 工业蜂箱供电不足。
    Power {
        /// 当前可用功率（瓦）。
        have: u32,
        /// 所需功率（瓦）。
        need: u32,
    },
    /// 温湿度超出当前蜂王的适宜窗口。
    Env(Vec<EnvMiss>),
    /// 输出空间不足，记录 `(物品 ID, 缺口数量)`。
    Space(Vec<(String, u32)>),
}

/// 蜂箱推进期间产生的状态事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HiveEvent {
    /// 完成一个工作周期。
    CycleDone {
        /// 周期完成的游戏时间戳（毫秒）。
        at_ms: u64,
        /// 实际产出的物品列表 `(物品 ID, 数量)`。
        produced: Vec<(String, u32)>,
        /// 因单周期上限丢弃的溢出量 `(物品 ID, 数量)`。
        discarded: Vec<(String, u64)>,
    },
    /// 在位蜂王寿命耗尽并完成换代。
    QueenDied {
        /// 蜂王换代的游戏时间戳（毫秒）。
        at_ms: u64,
        /// 换代结果（新生蜂与消耗液体）。
        newborn: Newborn,
    },
    /// 蜂箱进入停滞状态。
    Stalled {
        /// 停滞发生的游戏时间戳（毫秒）。
        at_ms: u64,
        /// 停滞原因。
        why: Stall,
    },
}

/// 蜂箱推进时访问的外部供电、输出空间与场地视图接口。
pub trait HiveIo {
    /// 当前可用功率（瓦）。
    fn power_w(&self) -> u32;
    /// 输出容器空间查询视图。
    fn space(&self) -> &dyn Space;
    /// 蜂箱所在场地环境视图。
    fn site(&self) -> &dyn SiteView;
}

/// 单次 [`crate::Hive::advance_to`] 调用的结果汇总。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HiveReport {
    /// 推进期间按时间顺序产生的事件。
    pub events: Vec<HiveEvent>,
    /// 本次推进消耗的电量积分（瓦·毫秒）。
    pub power_ms: u64,
}
