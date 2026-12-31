//! 玩家要什么：一个档位，加上单独改过的几项。
use super::{Item, Level};
use crate::voxel::pack::Tier;

/// 档位在六档里的位置，最低是 0。
pub const fn tier_index(tier: Tier) -> usize {
    match tier {
        Tier::Baseline => 0,
        Tier::Low => 1,
        Tier::Medium => 2,
        Tier::High => 3,
        Tier::Top => 4,
        Tier::Cinema => 5,
    }
}

/// 画质请求。没单独改过的项跟着档位的预设。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    /// 起始档位。
    pub tier: Tier,
    own: [Option<Level>; Item::ALL.len()],
}

impl Request {
    /// 整档，没有单独改过的项。
    pub const fn preset(tier: Tier) -> Self {
        Self {
            tier,
            own: [None; Item::ALL.len()],
        }
    }

    /// 单独改一项，其他不动。
    #[must_use]
    pub fn with(mut self, item: Item, level: Level) -> Self {
        self.own[item as usize] = Some(level);
        self
    }

    /// 让一项回到预设。
    #[must_use]
    pub fn without(mut self, item: Item) -> Self {
        self.own[item as usize] = None;
        self
    }

    /// 单独改过的值，没改过为 `None`。
    pub fn own(&self, item: Item) -> Option<Level> {
        self.own[item as usize]
    }

    /// 要的是哪一级。
    pub fn level(&self, item: Item) -> Level {
        let preset = item.spec().preset[tier_index(self.tier)];
        self.own(item).unwrap_or(preset)
    }
}
