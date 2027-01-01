//! 一批格子变了以后，哪些格要排入待查队列。
//!
//! 重力与支撑只排当下真会动的方块：空格与普通方块排进去也会在出队时被跳过，
//! 成片挖掘时却会占满每步的名额，把真正要落的方块拖后好几分钟。
//! 成批改动时先按区块粗查，附近区块都没有这类方块时整个跳过。
//! 流体排队的结果与逐格调用 [`FluidQueue::notify`] 完全相同，只是先用每区块一张的
//! 流体位图排除附近没有流体的格子，免得每格都查几十个邻格。

use crate::cells::{arr, Cells, Pos};
use crate::fall::key_of;
use crate::PhysicsState;
use mw_world::{coord, BlockId, BlockPos, BlockRegistry, Face, CHUNK_VOLUME};
use std::collections::BTreeMap;

/// 少于这么多格时逐格查邻格更快，不值得建位图。
const BITMAP_FROM: usize = 64;

/// 一个区块里哪些格是要找的方块；整块没有时为 `None`。
type Bits = Option<Box<[u64; CHUNK_VOLUME / 64]>>;

/// 按需建立的位图：某一类方块在哪些格子。
struct Marks {
    wanted: fn(&dyn BlockRegistry, BlockId) -> bool,
    include_waterlog: bool,
    index: BTreeMap<Pos, usize>,
    bits: Vec<Bits>,
    /// 最近查过的区块、它的位图序号，以及连同四周 26 个区块在内有没有这类方块。
    /// 成片改动按区块聚集，记住一个就够。
    last: Option<(Pos, usize, bool)>,
}

fn has(bits: &Bits, q: Pos) -> bool {
    let l = q.map(|v| (v & 15) as usize);
    let i = (l[1] << 8) | (l[2] << 4) | l[0];
    bits.as_ref()
        .is_some_and(|b| (b[i / 64] >> (i % 64)) & 1 == 1)
}

impl Marks {
    fn new(wanted: fn(&dyn BlockRegistry, BlockId) -> bool, include_waterlog: bool) -> Self {
        Self {
            wanted,
            include_waterlog,
            index: BTreeMap::new(),
            bits: Vec::new(),
            last: None,
        }
    }

    fn build(&self, cells: &Cells, chunk: Pos) -> Bits {
        let reg = cells.reg();
        let wl = self
            .include_waterlog
            .then(|| cells.chunk_waterlog(chunk))
            .flatten();
        if wl.as_ref().is_none_or(Vec::is_empty)
            && !cells.chunk_may_have(chunk, |b| (self.wanted)(reg, b))
        {
            return None;
        }
        let mut bits: Bits = None;
        // 相同方块多半连着，属性只查一次。
        let mut last = None;
        cells.each_block(chunk, &mut |i, b| {
            let hit = match last {
                Some((id, hit)) if id == b => hit,
                _ => (self.wanted)(reg, b),
            };
            last = Some((b, hit));
            if hit {
                bits.get_or_insert_with(|| Box::new([0; CHUNK_VOLUME / 64]))[i / 64] |=
                    1 << (i % 64);
            }
        });
        if let Some(list) = wl {
            for (i, _) in list {
                if i < CHUNK_VOLUME {
                    bits.get_or_insert_with(|| Box::new([0; CHUNK_VOLUME / 64]))[i / 64] |=
                        1 << (i % 64);
                }
            }
        }
        bits
    }

    fn slot(&mut self, cells: &Cells, chunk: Pos) -> usize {
        if let Some(&slot) = self.index.get(&chunk) {
            return slot;
        }
        let bits = self.build(cells, chunk);
        self.bits.push(bits);
        self.index.insert(chunk, self.bits.len() - 1);
        self.bits.len() - 1
    }

    /// 这个区块的位图序号，以及它和四周的区块里有没有这类方块。
    fn around(&mut self, cells: &Cells, chunk: Pos) -> (usize, bool) {
        if let Some((c, slot, found)) = self.last {
            if c == chunk {
                return (slot, found);
            }
        }
        let found = (0..27).any(|i| {
            let d = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1];
            let slot = self.slot(cells, [0, 1, 2].map(|a| chunk[a] + d[a]));
            self.bits[slot].is_some()
        });
        let slot = self.slot(cells, chunk);
        self.last = Some((chunk, slot, found));
        (slot, found)
    }

    /// 与 `p` 相隔不超过 `reach` 步（曼哈顿距离）的格子里有没有这类方块。
    fn near(&mut self, cells: &Cells, p: BlockPos, reach: i32) -> bool {
        let home = arr(p).map(|v| v >> 4);
        let (slot, found) = self.around(cells, home);
        if !found {
            return false;
        }
        let inside = arr(p)
            .iter()
            .all(|v| (coord(reach)..coord(16 - reach)).contains(&(v & 15)));
        if inside && self.bits[slot].is_none() {
            return false;
        }
        (-reach..=reach).any(|dx| {
            let left = reach - dx.abs();
            (-left..=left).any(|dy| {
                let left = left - dy.abs();
                (-left..=left).any(|dz| {
                    let q = [p.x + coord(dx), p.y + coord(dy), p.z + coord(dz)];
                    let chunk = q.map(|v| v >> 4);
                    let slot = if chunk == home {
                        slot
                    } else {
                        self.slot(cells, chunk)
                    };
                    has(&self.bits[slot], q)
                })
            })
        })
    }
}

impl PhysicsState {
    /// 这些格子变了：受影响的流体、重力与需支撑方块排入待查。
    pub(crate) fn observe(&mut self, cells: &Cells, changed: &[BlockPos]) {
        self.observe_changes(cells, changed, false);
    }

    pub(crate) fn observe_changes(
        &mut self,
        cells: &Cells,
        changed: &[BlockPos],
        fluid_step: bool,
    ) {
        let reg: &dyn BlockRegistry = cells.reg();
        let mut marks = (changed.len() >= BITMAP_FROM).then(|| {
            let loose = |reg: &dyn BlockRegistry, b| {
                reg.def(b).is_some_and(|d| d.falling || d.needs_support)
            };
            (
                Marks::new(|reg, b| reg.fluid(b).is_some(), true),
                Marks::new(loose, false),
                Marks::new(crate::leaves::is_leaf, false),
            )
        });
        if let Some(s) = &mut self.structural {
            for &p in changed {
                let removed = cells.block(p).is_some_and(|id| !reg.is_solid(id));
                // 流体步只能替换流体或可替换格。液位改变不影响支撑，凝固成实心格才需撤销旧扫描。
                if !fluid_step || !removed {
                    s.changed(p, removed);
                }
            }
        }
        self.leaves.note_placed(cells, changed);
        self.cave.observe_changed(cells, changed);
        let mut leaf_changed = Vec::new();
        for &p in changed {
            if !self.composters.is_empty()
                && self.composters.level(arr(p)) > 0
                && cells
                    .block(p)
                    .and_then(|b| reg.def(b))
                    .is_none_or(|d| d.name != crate::composter::COMPOSTER_BLOCK)
            {
                self.composters.remove(arr(p));
            }
            if !self.fall.handed.is_empty()
                || !self.fall.grid_only.is_empty()
                || !self.fall.defer_counts.is_empty()
            {
                let is_falling = cells
                    .block(p)
                    .is_some_and(|b| reg.def(b).is_some_and(|d| d.falling));
                if !is_falling {
                    let k = key_of(arr(p));
                    self.fall.handed.remove(&k);
                    self.fall.grid_only.remove(&k);
                    self.fall.defer_counts.remove(&k);
                }
            }
            // 逐格通知流体时看的是本格与六个邻格各自的邻格，正好是两步以内。
            if marks.as_mut().is_none_or(|(m, _, _)| m.near(cells, p, 2)) {
                self.fluid.notify(cells, p, self.fluid_steps);
            }
            if !self.leaves.entries.is_empty()
                || marks.as_mut().is_none_or(|(_, _, l)| l.near(cells, p, 1))
            {
                leaf_changed.push(p);
            }
            if marks.as_mut().is_some_and(|(_, m, _)| !m.near(cells, p, 1)) {
                continue;
            }
            let up = self.fall.up_face();
            let around = Face::ALL
                .iter()
                .map(|&f| (p.neighbor(f), up.is_none_or(|u| f == u)));
            for (q, may_fall) in around.chain([(p, true)]) {
                let Some((block, def)) =
                    cells.block(q).and_then(|b| reg.def(b).map(|def| (b, def)))
                else {
                    continue;
                };
                if may_fall && def.falling {
                    self.fall.gravity.insert(key_of(arr(q)));
                }
                if def.needs_support || cells.water_contact_product(block).is_some() {
                    self.fall.support.insert(key_of(arr(q)));
                }
            }
        }
        if !leaf_changed.is_empty() {
            self.leaves.observe(cells, &leaf_changed, self.fall_steps);
        }
    }
}
