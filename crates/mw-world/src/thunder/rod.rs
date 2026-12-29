//! 避雷针检索、铜氧化层清除与信号脉冲状态。

use super::{
    LIGHTNING_COPPER_RADIUS, LIGHTNING_ROD_BLOCK, LIGHTNING_ROD_PULSE_MS, LIGHTNING_ROD_RADIUS,
    LIGHTNING_ROD_SIGNAL,
};
use crate::block::{BlockId, BlockRegistry};
use crate::coords::{BlockPos, ChunkPos, CHUNK_SIZE};
use crate::world::BlockAccess;
use mw_coord::coord;
use std::collections::BTreeMap;

/// 追踪避雷针激活信号脉冲的确定性状态表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RodPulses {
    until_ms: BTreeMap<BlockPos, u64>,
}

impl RodPulses {
    /// 记录避雷针在 `now_ms` 被雷击，激活 15 强度短暂脉冲。
    pub fn trigger(&mut self, pos: BlockPos, now_ms: u64) {
        self.until_ms
            .insert(pos, now_ms.saturating_add(LIGHTNING_ROD_PULSE_MS));
    }

    /// 查询 `pos` 处避雷针在 `now_ms` 的信号强度（激活期为 15，否则为 0）。
    pub fn signal_at(&self, pos: BlockPos, now_ms: u64) -> u8 {
        if self.until_ms.get(&pos).is_some_and(|&u| now_ms < u) {
            LIGHTNING_ROD_SIGNAL
        } else {
            0
        }
    }

    /// 清理已过期的脉冲记录。
    pub fn prune(&mut self, now_ms: u64) {
        self.until_ms.retain(|_, &mut until| now_ms < until);
    }

    /// 当前是否没有任何激活脉冲。
    pub fn is_empty(&self) -> bool {
        self.until_ms.is_empty()
    }
}

/// 返回铜方块名清除一层氧化后的目标方块名；未氧化或非铜方块返回 `None`。
pub fn copper_deoxidize_name(name: &str) -> Option<String> {
    let body = name.strip_prefix("base:")?;
    if !body.contains("copper") {
        return None;
    }
    for (from, to) in [
        ("oxidized_", "weathered_"),
        ("weathered_", "exposed_"),
        ("exposed_", ""),
    ] {
        if let Some(rest) = body.strip_prefix(from) {
            return Some(format!("base:{to}{rest}"));
        }
    }
    for (from, to) in [
        ("_oxidized", "_weathered"),
        ("_weathered", "_exposed"),
        ("_exposed", ""),
    ] {
        if let Some(rest) = body.strip_suffix(from) {
            return Some(format!("base:{rest}{to}"));
        }
    }
    None
}

/// 在已加载区块内查找距离 `target` 128 格内最近的避雷针（按距离平方、再按坐标升序打破平局）。
pub fn find_nearest_rod(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    target: BlockPos,
    chunks: &[ChunkPos],
) -> Option<BlockPos> {
    let rod_id = reg.lookup(LIGHTNING_ROD_BLOCK)?;
    let max_sq = i128::from(LIGHTNING_ROD_RADIUS) * i128::from(LIGHTNING_ROD_RADIUS);
    let size = coord(CHUNK_SIZE);
    let size128 = i128::from(size);
    let mut best: Option<(i128, BlockPos)> = None;
    for &c in chunks {
        let (lo_x, lo_y, lo_z) = (
            i128::from(c.x) * size128,
            i128::from(c.y) * size128,
            i128::from(c.z) * size128,
        );
        let dx = axis_gap(i128::from(target.x), lo_x, lo_x + size128 - 1);
        let dy = axis_gap(i128::from(target.y), lo_y, lo_y + size128 - 1);
        let dz = axis_gap(i128::from(target.z), lo_z, lo_z + size128 - 1);
        if dx
            .saturating_mul(dx)
            .saturating_add(dy.saturating_mul(dy))
            .saturating_add(dz.saturating_mul(dz))
            > max_sq
        {
            continue;
        }
        let (min_x, min_y, min_z) = (c.x * size, c.y * size, c.z * size);
        for lx in 0..size {
            for ly in 0..size {
                for lz in 0..size {
                    let p = BlockPos::new(min_x + lx, min_y + ly, min_z + lz);
                    if world.block(p) != Some(rod_id) {
                        continue;
                    }
                    let d2 = dist_sq(target, p);
                    if d2 <= max_sq && best.is_none_or(|(b_d2, b_p)| (d2, p) < (b_d2, b_p)) {
                        best = Some((d2, p));
                    }
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

pub(super) fn collect_deoxidize(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    center: BlockPos,
) -> Vec<(BlockPos, BlockId)> {
    let r = LIGHTNING_COPPER_RADIUS;
    let mut out = Vec::new();
    for dx in -r..=r {
        for dy in -r..=r {
            for dz in -r..=r {
                let p = BlockPos::new(center.x + dx, center.y + dy, center.z + dz);
                let Some(def) = world.block(p).and_then(|b| reg.def(b)) else {
                    continue;
                };
                if let Some(next_id) = copper_deoxidize_name(&def.name).and_then(|n| reg.lookup(&n))
                {
                    out.push((p, next_id));
                }
            }
        }
    }
    out
}

fn axis_gap(v: i128, lo: i128, hi: i128) -> i128 {
    if v < lo {
        lo - v
    } else if v > hi {
        v - hi
    } else {
        0
    }
}

fn dist_sq(a: BlockPos, b: BlockPos) -> i128 {
    let dx = i128::from(a.x) - i128::from(b.x);
    let dy = i128::from(a.y) - i128::from(b.y);
    let dz = i128::from(a.z) - i128::from(b.z);
    dx * dx + dy * dy + dz * dz
}
