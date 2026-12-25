//! 圣所 4 座正交门座的点亮状态机与幂等操作结果。

use crate::ids::PEDESTAL_COUNT;
use crate::sanctum::pedestal_positions;
use mw_coord::Coord;
use serde::{Deserialize, Serialize};

/// 4 座门座全点亮时的位掩码。
pub const ALL_PEDESTALS_MASK: u8 = (1u8 << PEDESTAL_COUNT) - 1;

/// 圣所 4 座门座的点亮状态机。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PedestalState {
    /// 低 4 位分别对应 [`crate::sanctum::PEDESTAL_OFFSETS`] 顺序的 4 座门座。
    pub lit_mask: u8,
}

/// 尝试点亮圣所门座的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PedestalOutcome {
    /// 坐标或编号不属于 4 座门座之一。
    InvalidTarget,
    /// 该门座此前已经点亮。
    AlreadyLit,
    /// 成功点亮一座门座，但尚未凑齐 4 座。
    Lit {
        /// 当前已点亮总数（`1..=3`）。
        lit_count: u8,
    },
    /// 最后一座门座点亮，应立即打开中央 `3×3` 圣所传送门。
    PortalOpened {
        /// 当前已点亮总数（恒为 `4`）。
        lit_count: u8,
    },
}

impl PedestalState {
    /// 从原始掩码构建状态，拒绝高 4 位脏数据。
    pub fn from_mask(lit_mask: u8) -> Option<Self> {
        if lit_mask & !ALL_PEDESTALS_MASK != 0 {
            return None;
        }
        Some(Self { lit_mask })
    }

    /// 指定序号的门座是否已点亮。
    pub fn is_lit(&self, index: usize) -> bool {
        index < PEDESTAL_COUNT && (self.lit_mask & (1u8 << index)) != 0
    }

    /// 已点亮的门座数量（`0..=4`）。
    pub fn lit_count(&self) -> u8 {
        (self.lit_mask & ALL_PEDESTALS_MASK).count_ones() as u8
    }

    /// 是否全部 4 座门座都已点亮。
    pub fn all_lit(&self) -> bool {
        (self.lit_mask & ALL_PEDESTALS_MASK) == ALL_PEDESTALS_MASK
    }

    /// 按门座序号（`0..4`）执行幂等点亮。
    pub fn light(&mut self, index: usize) -> PedestalOutcome {
        if index >= PEDESTAL_COUNT {
            return PedestalOutcome::InvalidTarget;
        }
        let bit = 1u8 << index;
        if self.lit_mask & bit != 0 {
            return PedestalOutcome::AlreadyLit;
        }
        self.lit_mask |= bit;
        let lit_count = self.lit_count();
        if lit_count == PEDESTAL_COUNT as u8 {
            PedestalOutcome::PortalOpened { lit_count }
        } else {
            PedestalOutcome::Lit { lit_count }
        }
    }

    /// 按世界坐标匹配圣所 4 座门座并执行幂等点亮。
    pub fn light_at(&mut self, anchor: [Coord; 3], pos: [Coord; 3]) -> PedestalOutcome {
        let positions = pedestal_positions(anchor);
        match positions.iter().position(|&p| p == pos) {
            Some(idx) => self.light(idx),
            None => PedestalOutcome::InvalidTarget,
        }
    }
}
