//! 信号执行器元件的纯规则实现：活塞推拉规划、侦测器变化脉冲、投掷器轮询与音符音高。
//!
//! 所有状态与函数均为纯确定性，仅使用 64 位 [`Cell`] 坐标，不依赖墙钟、线程或 `unsafe`。

use crate::{Cell, FACES, MAX_LEVEL};

/// 活塞单次最多可推动的方块数量。
pub const PISTON_PUSH_LIMIT: usize = 12;

/// 侦测器默认脉冲持续步数（单拍）。
pub const OBSERVER_PULSE_TICKS: u8 = 1;

/// 活塞执行动作类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PistonAction {
    /// 伸出并推动前方方块链。
    Extend,
    /// 收回；粘性活塞可拉回紧邻的一格方块。
    Retract,
}

/// 活塞移动单个方块的原子指令。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PistonMove {
    /// 原坐标。
    pub from: Cell,
    /// 目标坐标。
    pub to: Cell,
    /// 被移动的方块编号。
    pub block_id: u32,
}

/// 活塞推拉规划结果；[`Self::moves`] 按从远到近排序，依次应用不会覆盖未移动方块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PistonPlan {
    /// 执行动作（伸出或收回）。
    pub action: PistonAction,
    /// 是否为粘性活塞。
    pub sticky: bool,
    /// 原子移动清单（伸出时由远及近）。
    pub moves: Vec<PistonMove>,
}

/// 活塞规划被拒绝的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PistonReject {
    /// 朝向编号超出 [`FACES`] 范围（0..6）。
    InvalidDirection,
    /// 推动链中遇到不可推动方块。
    ImmovableBlock {
        /// 阻挡格坐标。
        cell: Cell,
        /// 不可推动的方块编号。
        block_id: u32,
    },
    /// 需推动的方块数超过 [`PISTON_PUSH_LIMIT`]。
    PushLimitExceeded {
        /// 实际连续非空方块数。
        count: usize,
    },
}

#[inline]
fn step_cell(c: Cell, dir: Cell) -> Cell {
    [
        c[0].wrapping_add(dir[0]),
        c[1].wrapping_add(dir[1]),
        c[2].wrapping_add(dir[2]),
    ]
}

/// 根据当前供电与伸出状态规划活塞的原子推拉移动清单。
///
/// `origin` 为 64 位活塞本体坐标，`face` 为 [`FACES`] 索引（0..6）；返回 `Ok(None)` 表示无需动作。
/// 收回时查询应忽略活塞自身的伸出头。若目标格另有方块，只收回活塞，不拉入方块。
pub fn plan_piston_push(
    origin: Cell,
    face: usize,
    sticky: bool,
    powered: bool,
    extended: bool,
    query_block: impl Fn(Cell) -> Option<u32>,
    is_movable: impl Fn(u32) -> bool,
) -> Result<Option<PistonPlan>, PistonReject> {
    let Some(&dir) = FACES.get(face) else {
        return Err(PistonReject::InvalidDirection);
    };
    if powered == extended {
        return Ok(None);
    }

    let head = step_cell(origin, dir);
    if powered {
        let mut chain = Vec::new();
        let mut cursor = head;
        while let Some(block_id) = query_block(cursor) {
            if !is_movable(block_id) {
                return Err(PistonReject::ImmovableBlock {
                    cell: cursor,
                    block_id,
                });
            }
            if chain.len() == PISTON_PUSH_LIMIT {
                return Err(PistonReject::PushLimitExceeded {
                    count: chain.len() + 1,
                });
            }
            chain.push((cursor, block_id));
            cursor = step_cell(cursor, dir);
        }
        let moves = chain
            .into_iter()
            .rev()
            .map(|(from, block_id)| PistonMove {
                from,
                to: step_cell(from, dir),
                block_id,
            })
            .collect();
        return Ok(Some(PistonPlan {
            action: PistonAction::Extend,
            sticky,
            moves,
        }));
    }

    let mut moves = Vec::new();
    if sticky && query_block(head).is_none() {
        let pull_from = step_cell(head, dir);
        if let Some(block_id) = query_block(pull_from).filter(|&id| is_movable(id)) {
            moves.push(PistonMove {
                from: pull_from,
                to: head,
                block_id,
            });
        }
    }
    Ok(Some(PistonPlan {
        action: PistonAction::Retract,
        sticky,
        moves,
    }))
}

/// 侦测器状态：监测面向格方块编号变化并输出固定时长的满强度脉冲。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ObserverState {
    last_block: u32,
    pulse_remaining: u8,
    pulse_ticks: u8,
}

impl Default for ObserverState {
    fn default() -> Self {
        Self::new(0)
    }
}

impl ObserverState {
    /// 以初始方块编号创建侦测器，使用默认单拍脉冲时长 [`OBSERVER_PULSE_TICKS`]。
    pub const fn new(initial_block: u32) -> Self {
        Self {
            last_block: initial_block,
            pulse_remaining: 0,
            pulse_ticks: OBSERVER_PULSE_TICKS,
        }
    }

    /// 以初始方块编号和自定义脉冲时长创建侦测器（至少 1 步）。
    pub const fn with_pulse_ticks(initial_block: u32, pulse_ticks: u8) -> Self {
        let ticks = if pulse_ticks == 0 { 1 } else { pulse_ticks };
        Self {
            last_block: initial_block,
            pulse_remaining: 0,
            pulse_ticks: ticks,
        }
    }

    /// 采样面向格当前方块编号并推进一步；变化时重置脉冲倒计时，脉冲期内返回 [`MAX_LEVEL`]。
    pub fn observe(&mut self, block_id: u32) -> u8 {
        if block_id != self.last_block {
            self.last_block = block_id;
            self.pulse_remaining = self.pulse_ticks;
        }
        if self.pulse_remaining > 0 {
            self.pulse_remaining -= 1;
            MAX_LEVEL
        } else {
            0
        }
    }

    /// 最近一次记录的方块编号。
    pub const fn last_block(&self) -> u32 {
        self.last_block
    }

    /// 剩余脉冲步数。
    pub const fn pulse_remaining(&self) -> u8 {
        self.pulse_remaining
    }

    /// 当前是否仍在脉冲期内。
    pub const fn is_pulsing(&self) -> bool {
        self.pulse_remaining > 0
    }
}

/// 发射器/投掷器轮询状态：按固定顺序在非空槽位间确定性轮转选择待动作槽位。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DispenserState {
    next_slot: usize,
}

impl DispenserState {
    /// 创建从 0 号槽位开始轮询的状态。
    pub const fn new() -> Self {
        Self { next_slot: 0 }
    }

    /// 以指定的起始轮询槽位索引创建状态（用于存档恢复）。
    pub const fn with_next_slot(next_slot: usize) -> Self {
        Self { next_slot }
    }

    /// 当前起始轮询槽位索引。
    pub const fn next_slot(&self) -> usize {
        self.next_slot
    }

    /// 重置轮询游标至 0 号槽位。
    pub fn reset(&mut self) {
        self.next_slot = 0;
    }

    /// 从 `slot_counts` 中按轮询顺序挑选下一个非空槽位索引，全空或空切片返回 `None`。
    pub fn select_next(&mut self, slot_counts: &[u32]) -> Option<usize> {
        let len = slot_counts.len();
        if len == 0 {
            return None;
        }
        let start = self.next_slot % len;
        for offset in 0..len {
            let idx = (start + offset) % len;
            if slot_counts[idx] > 0 {
                self.next_slot = (idx + 1) % len;
                return Some(idx);
            }
        }
        None
    }
}

mod note_pitch;
mod sticky;
pub use note_pitch::NotePitch;
pub use sticky::{plan_sticky_piston_push, StickyKind};

#[cfg(test)]
mod sticky_tests;
#[cfg(test)]
mod tests;
