//! 流体：按游戏刻推进的“拉取”式元胞更新，规则移植自 `mw_world::fluid_sim`。
//!
//! 到期的格子只按邻居当前状态算自己的下一状态，同一步的格子先全部算完再一起写入，
//! 结果与处理顺序无关。一个流体刻就是一个流体步，到期时刻用流体步序号计。

use crate::cells::{arr, bp, Cells, Pos};
use mw_world::fluid::replaceable;
use mw_world::{coord, BlockId, BlockPos, BlockRegistry, FluidInfo, CHUNK_SIZE};
use std::collections::BTreeSet;

const HORIZONTAL: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];
const ALL6: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 待更新的格子：`(到期流体刻, 位置)`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FluidQueue {
    pub(crate) due: BTreeSet<(u64, Pos)>,
}

impl FluidQueue {
    /// 方块变化后：本格和六个邻格重新计算，延迟取其中最快的流体类别。
    /// 头顶是源时，源四周的格子也要重算：它能不能向旁边流取决于脚下这一格。
    pub(crate) fn notify(&mut self, cells: &Cells, pos: BlockPos, now: u64) {
        let above = pos.offset([0, 1, 0]);
        let perched = cells.fluid_at(above).is_some_and(|f| f.is_source());
        let beside = HORIZONTAL.iter().filter(|_| perched);
        let beside = beside.map(|&d| above.offset(d));
        let around = ALL6.iter().map(|&d| pos.offset(d)).chain(beside);
        for p in std::iter::once(pos).chain(around) {
            if cells.block(p).is_some() {
                if let Some(delay) = interval_at(cells, p) {
                    self.due.insert((now + delay, arr(p)));
                }
            }
        }
    }

    /// 新载入区块里真正会变化的格子：流体格本身（含伴生含水格）和紧邻它的可替换空位。
    pub(crate) fn notify_chunk(&mut self, cells: &Cells, chunk: Pos, now: u64) {
        let reg = cells.reg();
        let wl = cells.chunk_waterlog(chunk);
        if wl.as_ref().is_none_or(Vec::is_empty)
            && !cells.chunk_may_have(chunk, |id| reg.fluid(id).is_some())
        {
            return;
        }
        let origin = chunk.map(|c| c * coord(CHUNK_SIZE));
        let mut seed_pos = |lin: usize, info: FluidInfo| {
            let lin = lin as i32;
            let (x, y, z) = (
                lin % CHUNK_SIZE,
                lin / CHUNK_SIZE / CHUNK_SIZE,
                lin / CHUNK_SIZE % CHUNK_SIZE,
            );
            let pos = bp([
                origin[0] + coord(x),
                origin[1] + coord(y),
                origin[2] + coord(z),
            ]);
            let delay = reg.fluid_kind(info.kind).map_or(1, |k| k.tick_interval) as u64;
            if next_state(cells, pos).is_some() {
                self.due.insert((now + delay, arr(pos)));
            }
            for d in ALL6 {
                let n = pos.offset(d);
                let open = cells.block(n).is_some_and(|b| replaceable(reg, b));
                if open && next_state(cells, n).is_some() {
                    self.due.insert((now + delay, arr(n)));
                }
            }
        };
        cells.each_block(chunk, &mut |lin, block| {
            if let Some(info) = reg.fluid(block) {
                seed_pos(lin, info);
            }
        });
        if let Some(list) = wl {
            for (lin, info) in list {
                seed_pos(lin, info);
            }
        }
    }

    /// 推进一个流体刻 `now`：到期的至多 `budget` 格一起更新，超出的与不在 `active` 内的留在队列里。
    /// 返回实际改变的格子。
    pub(crate) fn step_in(
        &mut self,
        cells: &mut Cells,
        now: u64,
        budget: usize,
        active: Option<&BTreeSet<Pos>>,
    ) -> Vec<BlockPos> {
        let mut batch: BTreeSet<Pos> = BTreeSet::new();
        let mut taken: Vec<(u64, Pos)> = Vec::new();
        for &(t, p) in &self.due {
            if t > now || batch.len() >= budget {
                break;
            }
            if active.is_some_and(|set| !set.contains(&p.map(|c| c.div_euclid(coord(CHUNK_SIZE)))))
            {
                continue;
            }
            taken.push((t, p));
            if cells.block(bp(p)).is_some() {
                batch.insert(p);
            }
        }
        for entry in taken {
            self.due.remove(&entry);
        }
        let updates: Vec<(BlockPos, BlockId)> = batch
            .iter()
            .filter_map(|&p| next_state(cells, bp(p)).map(|b| (bp(p), b)))
            .collect();
        let mut changed = Vec::new();
        for &(p, b) in &updates {
            if cells.set(p, b) {
                changed.push(p);
            }
        }
        for &(p, _) in &updates {
            self.notify(cells, p, now);
        }
        changed
    }
}

fn interval_at(cells: &Cells, pos: BlockPos) -> Option<u64> {
    let reg = cells.reg();
    std::iter::once(pos)
        .chain(ALL6.iter().map(|&d| pos.offset(d)))
        .filter_map(|p| cells.fluid_at(p).and_then(|f| reg.fluid_kind(f.kind)))
        .map(|k| k.tick_interval as u64)
        .min()
}

/// 格子 `pos` 的下一状态。不变时返回 `None`。
pub(crate) fn next_state(cells: &Cells, pos: BlockPos) -> Option<BlockId> {
    let reg = cells.reg();
    let cur = cells.block(pos)?;
    if cells.waterlog(pos).is_some() {
        return None;
    }
    let cur_fluid = reg.fluid(cur);
    if cur_fluid.is_none() && !replaceable(reg, cur) {
        return None;
    }
    // 接触反应只作用于已有的流体。
    if let Some(info) = cur_fluid {
        if let Some(next) = resolve_contact(cells, pos, cur, info, reg) {
            return next;
        }
        if info.is_source() {
            return None;
        }
    }
    let target = match best_supply(cells, pos, reg) {
        Some(b) => reg.fluid_block(b.kind, b.level)?,
        None => BlockId(0),
    };
    // 非流体、非空气的可替换方块（植物）没有流体支撑时保持原样。
    if target == BlockId(0) && cur_fluid.is_none() {
        return None;
    }
    (target != cur).then_some(target)
}

/// 流体接触反应：按固定顺序 `ALL6` 检查六个邻格（含顶面 `[0, 1, 0]`）。
/// 命中异类流体时，源方块转为 `on_source`，流动方块转为 `on_flow`。
fn resolve_contact(
    cells: &Cells,
    pos: BlockPos,
    cur: BlockId,
    info: FluidInfo,
    reg: &dyn BlockRegistry,
) -> Option<Option<BlockId>> {
    let def = reg.fluid_kind(info.kind)?;
    for c in &def.contacts {
        if ALL6.iter().any(|&d| {
            let n = pos.offset(d);
            cells.fluid_passes(n, [-d[0], -d[1], -d[2]])
                && cells.fluid_at(n).is_some_and(|f| f.kind == c.other)
        }) {
            let to = if info.is_source() {
                c.on_source
            } else {
                c.on_flow
            };
            return Some((to != cur).then_some(to));
        }
    }
    None
}

/// 邻居供给的最大液位，两个相邻的源夹住且下方稳固时升为源。
fn best_supply(cells: &Cells, pos: BlockPos, reg: &dyn BlockRegistry) -> Option<FluidInfo> {
    let at = |p: BlockPos| cells.block(p);
    let fat = |d: [i32; 3]| cells.fluid_at(pos.offset(d));
    let mut best: Option<FluidInfo> = None;
    let mut consider = |kind: u8, level: u8| {
        if level > 0 && best.is_none_or(|b| level > b.level || (level == b.level && kind < b.kind))
        {
            best = Some(FluidInfo { kind, level });
        }
    };
    let above = pos.offset([0, 1, 0]);
    if let Some(f) = cells.fluid_at(above) {
        if cells.fluid_passes(above, [0, -1, 0]) {
            consider(f.kind, reg.fluid_kind(f.kind).map_or(0, |k| k.max_flow));
        }
    }
    for d in HORIZONTAL {
        let n = pos.offset(d);
        let Some(f) = fat(d) else { continue };
        if !cells.fluid_passes(n, [-d[0], 0, -d[2]]) {
            continue;
        }
        // 邻居下方还能往下流时，它不再水平扩散；源压在同类源上是静止水体，照样向旁边流。
        let below_pos = n.offset([0, -1, 0]);
        let below = at(below_pos).unwrap_or(BlockId(0));
        let column = cells.fluid_at(below_pos).filter(|b| b.kind == f.kind);
        let falls = (replaceable(reg, below) && cells.waterlog(below_pos).is_none())
            || column.is_some_and(|b| !(f.is_source() && b.is_source()));
        if falls {
            continue;
        }
        let max = reg.fluid_kind(f.kind).map_or(0, |k| k.max_flow);
        consider(f.kind, if f.is_source() { max } else { f.level - 1 });
    }
    let b = best?;
    if reg.fluid_kind(b.kind).is_some_and(|k| k.infinite) {
        let sources = HORIZONTAL
            .iter()
            .filter_map(|&d| at(pos.offset(d)).and_then(|id| reg.fluid(id)))
            .filter(|f| f.kind == b.kind && f.is_source())
            .count();
        let below_pos = pos.offset([0, -1, 0]);
        let below = at(below_pos).unwrap_or(BlockId(0));
        let firm = reg.is_solid(below)
            || cells
                .fluid_at(below_pos)
                .is_some_and(|f| f.kind == b.kind && f.is_source());
        if sources >= 2 && firm {
            return Some(FluidInfo {
                kind: b.kind,
                level: FluidInfo::SOURCE,
            });
        }
    }
    Some(b)
}

#[cfg(test)]
mod tests;
