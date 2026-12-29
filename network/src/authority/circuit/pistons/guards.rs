//! 活塞同刻容器状态跟踪、64 位坐标溢出核验与玩家落点碰撞检查。

use crate::authority::block_table::BlockTable;
use mw_circuit::Cell;
use mw_coord::Coord;
use mw_world::{BlockAccess, BlockId, BlockPos, Chunk, ChunkPos};
use std::collections::{BTreeMap, BTreeSet};

/// 玩家站立碰撞包络（与 `presence::motion` 一致）。
const BODY_LO: [f64; 3] = [-0.2999, 0.0001, -0.2999];
const BODY_HI: [f64; 3] = [0.2999, 1.7999, 0.2999];

/// 带溢出检查的 64 位格点步进，防止在 `i64::MIN/MAX` 边界发生回绕。
pub(super) fn step_cell_checked(c: Cell, dir: Cell) -> Option<Cell> {
    Some([
        c[0].checked_add(dir[0])?,
        c[1].checked_add(dir[1])?,
        c[2].checked_add(dir[2])?,
    ])
}

/// 跟踪本刻多笔活塞行程对容器状态的链式搬移，维持 `当前格 -> 提交前原格` 的单射映射。
#[derive(Default)]
pub(super) struct PendingStateMoves {
    at: BTreeMap<Cell, Cell>,
    lifted_orig: BTreeSet<Cell>,
}

impl PendingStateMoves {
    /// 按两阶段（先全部提起、再写入落点）登记一笔活塞行程，保证同刻接力与互换不丢不重。
    pub(super) fn apply_stroke(
        &mut self,
        raw_moves: &[(Cell, Cell, u32)],
        has_orig_state: impl Fn(Cell) -> bool,
    ) {
        let mut lifted = Vec::new();
        for &(from, to, _) in raw_moves {
            let orig = if let Some(orig) = self.at.remove(&from) {
                Some(orig)
            } else if !self.lifted_orig.contains(&from) && has_orig_state(from) {
                self.lifted_orig.insert(from);
                Some(from)
            } else {
                None
            };
            if let Some(orig) = orig {
                lifted.push((to, orig));
            }
        }
        for (to, orig) in lifted {
            self.at.insert(to, orig);
        }
    }

    /// 导出净搬移 `(提交前原格, 最终落点)` 双射列表，跳过原地往返项。
    pub(super) fn net_moves(&self) -> Vec<(Cell, Cell)> {
        self.at
            .iter()
            .filter_map(|(&final_pos, &orig_pos)| {
                (orig_pos != final_pos).then_some((orig_pos, final_pos))
            })
            .collect()
    }
}

struct ChunksView<'a>(&'a BTreeMap<ChunkPos, Chunk>);

impl BlockAccess for ChunksView<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.0.get(&pos.chunk()).map(|c| c.get(pos.local()))
    }
}

/// 位置有限且水平方向位于世界边界内。
pub(super) fn in_world(feet: [f64; 3]) -> bool {
    feet[1].is_finite() && mw_world::in_horizontal_bounds_f64(feet[0], feet[2])
}

/// 核验玩家落在 `feet` 时是否有限、未越界、涉及区块已载入且脚/身不与实体碰撞盒重叠。
pub(super) fn body_clear_at(
    chunks: &BTreeMap<ChunkPos, Chunk>,
    table: &BlockTable,
    feet: [f64; 3],
) -> bool {
    if !in_world(feet) {
        return false;
    }
    let view = ChunksView(chunks);
    let span = |i: usize| {
        (feet[i] + BODY_LO[i]).floor() as Coord..=(feet[i] + BODY_HI[i]).floor() as Coord
    };
    for x in span(0) {
        for y in span(1) {
            for z in span(2) {
                let p = BlockPos::new(x, y, z);
                if !chunks.contains_key(&p.chunk()) {
                    return false;
                }
                for &b in table.walk_boxes(&view, p).as_slice() {
                    let overlaps = (0..3).all(|i| {
                        let c = [x, y, z][i] as f64;
                        let min = c + f64::from(b.min[i]) / 32.0;
                        let max = c + f64::from(b.max[i]) / 32.0;
                        feet[i] + BODY_HI[i] > min && feet[i] + BODY_LO[i] < max
                    });
                    if overlaps {
                        return false;
                    }
                }
            }
        }
    }
    true
}
