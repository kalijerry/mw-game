//! 温室库存、阻塞原因与推进事件类型。

use mw_genome::EnvMiss;

/// 温室共享的耗材库存。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GhStock {
    /// 肥料库存（份），每份补充 100 点养分池。
    pub fertilizer: u32,
    /// 水库存（微份），每株每阶段消耗 10 微份。
    pub water_micro: u32,
    /// 暖房用的温水（毫升）。没有也能种，只是长得慢。
    pub warm_ml: u32,
}
/// 一株作物每个阶段暖房要用的温水（毫升）。待平衡。
pub const WARM_ML_PER_STAGE: u32 = 250;
/// 暖着的阶段时长是平时的百分之几。待平衡。
pub const WARM_PACING_PERCENT: u32 = 80;

impl GhStock {
    /// 一个 `count` 株的槽要开始新阶段：温水够整槽用就用掉，返回这一阶段的时长百分数。
    pub(crate) fn warm(&mut self, count: u8, pacing_percent: u32) -> u32 {
        let need = u32::from(count) * WARM_ML_PER_STAGE;
        if self.warm_ml < need {
            return pacing_percent;
        }
        self.warm_ml -= need;
        pacing_percent * WARM_PACING_PERCENT / 100
    }
}

/// 温室种植槽暂停推进或收获受阻的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GhBlock {
    /// 首阶段缺少指定的基质方块。
    Substrate(String),
    /// 应用气候平移后温湿度仍超出耐受窗口。
    Climate(Vec<EnvMiss>),
    /// 共享水库存不足。
    Water {
        /// 缺少的水量（微份）。
        missing: u32,
    },
    /// 养分池与肥料库存合计不足以启动本阶段。
    Nutrient {
        /// 本阶段所需总养分。
        need: u32,
        /// 当前养分池与全部肥料折算后的可用养分。
        have: u32,
    },
    /// 输出容器空间不足，无法容纳本次收获物（列表为物品标识与缺口数）。
    Output(Vec<(String, u32)>),
}

/// 温室推进时产生的结算事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GhEvent {
    /// 指定槽位在 `at_ms` 完成收获。
    Harvest {
        /// 种植槽下标。
        slot: usize,
        /// 收获发生的游戏毫秒时刻。
        at_ms: u64,
        /// 实际产出的物品件数。
        items: u32,
    },
    /// 指定槽位在 `at_ms` 首次进入阻塞状态。
    Blocked {
        /// 种植槽下标。
        slot: usize,
        /// 阻塞发生的游戏毫秒时刻。
        at_ms: u64,
        /// 阻塞原因。
        why: GhBlock,
    },
}
