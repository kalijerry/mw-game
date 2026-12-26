//! 训练场在权威侧从格心查到格心。观察只返回可见性，出口分别核对射路。

use crate::{Cell, Gate};

/// 小场景单轴最大跨度。超限在访问地形之前拒绝。
pub const MAX_SPAN: u64 = 256;

/// 场景在当前游戏时刻给出的格况。查询不应触发加载。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voxel {
    /// 已知净空。
    Air,
    /// 实心遮挡。
    Solid,
    /// 透明但禁止射击，如封锁的轨道。
    Forbidden,
    /// 未载入或无法确认。
    Unknown,
}

/// 权威侧射路诊断。不可直接作为观察员收到的报告。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trace {
    /// 全程净空。
    Clear,
    /// 首次遇到实心格。
    Blocked(Cell),
    /// 首次进入禁射格。
    Forbidden(Cell),
    /// 未知格或超过训练场范围。
    Unverified,
}

impl From<Trace> for Gate {
    fn from(result: Trace) -> Self {
        match result {
            Trace::Clear => Gate::Open,
            Trace::Blocked(cell) => Gate::Blocked(cell),
            Trace::Forbidden(_) | Trace::Unverified => Gate::Forbidden,
        }
    }
}

/// 仅判断目视，禁射区不挡光。失观时调用方应向训练局传入空观测。
pub fn visible(eye: Cell, target: Cell, mut query: impl FnMut(Cell) -> Voxel) -> bool {
    trace(eye, target, |cell| match query(cell) {
        Voxel::Forbidden => Voxel::Air,
        other => other,
    }) == Trace::Clear
}

/// 对一个实际出口查线，未知时停火。
pub fn gate(outlet: Cell, target: Cell, query: impl FnMut(Cell) -> Voxel) -> Gate {
    trace(outlet, target, query).into()
}

/// 返回从起格到靶格的首个限制，两端也检查。靶与出口自身占用由场景排除。
/// 擦边、过角均检查所有接触格，同距按横、竖、横竖、纵及其组合顺序判定。
pub fn trace(start: Cell, target: Cell, mut query: impl FnMut(Cell) -> Voxel) -> Trace {
    let axes = [0, 1, 2];
    let span = axes.map(|i| target[i].abs_diff(start[i]));
    if span.iter().any(|&length| length > MAX_SPAN) {
        return Trace::Unverified;
    }
    if let Some(stop) = restriction(start, query(start)) {
        return stop;
    }

    // 格心到第一个面走半格，之后每次一格。用各轴跨度之积作公分母的
    // 一半，精确比较过面时刻。跨度受限，乘积至多为 256 的三次方。
    let scale: u64 = span.map(|n| n.max(1)).into_iter().product();
    let half = span.map(|n| scale.checked_div(n).unwrap_or(u64::MAX));
    let mut next = half;
    let step: Cell = axes.map(|i| match target[i].cmp(&start[i]) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    });
    let mut current = start;
    while current != target {
        let first = next[0].min(next[1]).min(next[2]);
        let mut crossed = 0;
        for i in axes {
            if next[i] == first {
                crossed |= 1 << i;
                next[i] += 2 * half[i];
            }
        }
        // 同时过多个面时，先查各相邻格，最后才移入对角格。
        for mask in 1..=crossed {
            if mask & crossed != mask {
                continue;
            }
            let mut cell = current;
            for i in axes {
                if mask & (1 << i) != 0 {
                    cell[i] += step[i];
                }
            }
            if let Some(stop) = restriction(cell, query(cell)) {
                return stop;
            }
            if mask == crossed {
                current = cell;
            }
        }
    }
    Trace::Clear
}

fn restriction(cell: Cell, voxel: Voxel) -> Option<Trace> {
    match voxel {
        Voxel::Air => None,
        Voxel::Solid => Some(Trace::Blocked(cell)),
        Voxel::Forbidden => Some(Trace::Forbidden(cell)),
        Voxel::Unknown => Some(Trace::Unverified),
    }
}
