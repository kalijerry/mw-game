//! 地壳萃取塔的稳定选矿周期。

use crate::wrr_sequence;

/// 可从存档光标恢复的平滑加权出矿序列。权重并列时保留成分顺序。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Cycle {
    components: Vec<(u32, u32)>,
    sequence: Vec<usize>,
    cursor: usize,
}

impl Cycle {
    /// 从去重、非零的成分及块数权重建立周期。
    pub fn new(components: Vec<(u32, u32)>) -> Option<Self> {
        let weights: Vec<u32> = components.iter().map(|&(_, weight)| weight).collect();
        let total = weights
            .iter()
            .try_fold(0usize, |total, &weight| total.checked_add(weight as usize))?;
        if total > MAX_CYCLE_BLOCKS || weights.contains(&0) {
            return None;
        }
        Some(Self {
            sequence: wrr_sequence(&weights, total),
            components,
            cursor: 0,
        })
    }

    /// 成分及其块数权重。
    pub fn components(&self) -> &[(u32, u32)] {
        &self.components
    }

    /// 下一块矿的物品编号。
    pub fn next_item(&self) -> Option<u32> {
        Some(self.components[*self.sequence.get(self.cursor)?].0)
    }

    /// 完成一块后前进。上游必须先确认产物已入缓冲。
    pub fn commit(&mut self) {
        if !self.sequence.is_empty() {
            self.cursor = (self.cursor + 1) % self.sequence.len();
        }
    }

    /// 本轮下一块的稳定偏移。
    pub fn cursor(&self) -> u32 {
        self.cursor as u32
    }

    /// 恢复偏移，空轮只接受零。
    pub fn restore_cursor(&mut self, cursor: u32) -> bool {
        let cursor = cursor as usize;
        if cursor >= self.sequence.len().max(1) {
            return false;
        }
        self.cursor = cursor;
        true
    }
}

/// 限制损坏存档带来的序列缓存分配。
pub const MAX_CYCLE_BLOCKS: usize = 4096;
