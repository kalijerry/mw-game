//! 场地环境视图、前置条件定义与缺项判定规则。

use serde::Deserialize;

use crate::Climate;

/// 判定环境条件时由调用方提供的只读场地视图。
pub trait SiteView {
    /// 返回场地当前的温湿度等级。
    fn climate(&self) -> Climate;
    /// 判断指定方块是否出现在给定半径内。
    fn block_within(&self, block: &str, radius: u8) -> bool;
    /// 返回可用流体量（微份）。
    fn fluid_micro(&self, fluid: &str) -> u32;
    /// 返回场地所属区域标识。
    fn region(&self) -> &str;
}

/// 单条环境前置条件（支持 `snake_case` 反序列化）。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cond {
    /// 湿度等级不低于给定阈值。
    HumidAtLeast(u8),
    /// 湿度等级不高于给定阈值。
    HumidAtMost(u8),
    /// 温度等级不低于给定阈值。
    TempAtLeast(u8),
    /// 温度等级不高于给定阈值。
    TempAtMost(u8),
    /// 给定半径内须存在指定方块。
    NearBlock {
        /// 目标方块标识。
        block: String,
        /// 检测半径（格，须大于 0）。
        radius: u8,
    },
    /// 场地须具备指定量的流体。
    Fluid {
        /// 流体标识。
        name: String,
        /// 所需流体量（微份，须大于 0）。
        micro: u32,
    },
    /// 须位于指定区域标识内。
    Region(String),
}

/// 条件未满足时的缺项描述。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    /// 湿度不满足要求。
    Humid {
        /// 目标湿度阈值。
        need: u8,
        /// 当前湿度等级。
        have: u8,
    },
    /// 温度不满足要求。
    Temp {
        /// 目标温度阈值。
        need: u8,
        /// 当前温度等级。
        have: u8,
    },
    /// 检测半径内缺少指定方块。
    Block(String),
    /// 流体量不足。
    Fluid {
        /// 流体标识。
        name: String,
        /// 所需微份。
        need: u32,
        /// 当前微份。
        have: u32,
    },
    /// 当前区域与要求不匹配。
    Region(String),
}

impl Cond {
    pub(crate) fn valid(&self) -> bool {
        match self {
            Self::HumidAtLeast(n) | Self::HumidAtMost(n) => *n <= 2,
            Self::TempAtLeast(n) | Self::TempAtMost(n) => *n <= 4,
            Self::NearBlock { block, radius } => !block.is_empty() && *radius > 0,
            Self::Fluid { name, micro } => !name.is_empty() && *micro > 0,
            Self::Region(id) => !id.is_empty(),
        }
    }

    /// 检查给定场地是否满足本条件；不满足时返回对应缺项。
    pub fn missing(&self, site: &dyn SiteView) -> Option<Missing> {
        match self {
            &Self::HumidAtLeast(need) | &Self::HumidAtMost(need) => {
                let have = site.climate().humid;
                let low = matches!(self, Self::HumidAtLeast(_));
                ((low && have < need) || (!low && have > need))
                    .then_some(Missing::Humid { need, have })
            }
            &Self::TempAtLeast(need) | &Self::TempAtMost(need) => {
                let have = site.climate().temp;
                let low = matches!(self, Self::TempAtLeast(_));
                ((low && have < need) || (!low && have > need))
                    .then_some(Missing::Temp { need, have })
            }
            Self::NearBlock { block, radius } => {
                (!site.block_within(block, *radius)).then(|| Missing::Block(block.clone()))
            }
            Self::Fluid { name, micro } => {
                let have = site.fluid_micro(name);
                (have < *micro).then(|| Missing::Fluid {
                    name: name.clone(),
                    need: *micro,
                    have,
                })
            }
            Self::Region(id) => (site.region() != id).then(|| Missing::Region(id.clone())),
        }
    }
}
