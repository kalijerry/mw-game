//! 从 `state` 拆出：`notify_changed_many`、`notify_chunk`、`forget_chunks` 等。

use super::*;
use std::collections::BTreeSet;

impl PhysicsState {
    /// 宿主一次改了许多格：排队结果与逐格调用 [`Self::notify_changed`] 相同，
    /// 前提是这些格子都已写进 `view`。成片挖掘和爆炸走这里。
    pub fn notify_changed_many(&mut self, view: &dyn PhysicsRead, positions: &[Pos]) {
        let changed: Vec<BlockPos> = positions.iter().map(|&p| bp(p)).collect();
        self.observe(&Cells::new(view), &changed);
    }

    /// 区块载入：排队更新会变化的流体，并补查接缝两侧的遇水转化。
    pub fn notify_chunk(&mut self, view: &dyn PhysicsRead, chunk: Pos) {
        if let Some(s) = &mut self.structural {
            s.loaded(chunk);
        }
        let cells = Cells::new(view);
        self.fluid.notify_chunk(&cells, chunk, self.fluid_steps);
        crate::water_contact::enqueue_chunk_seams(&mut self.fall.support, &cells, chunk, true);
    }

    /// 区块卸载：丢弃其中的待查项。
    pub fn forget_chunks(&mut self, chunks: &[Pos]) {
        if let Some(s) = &mut self.structural {
            s.unloaded(chunks);
        }
        let chunks: BTreeSet<Pos> = chunks.iter().copied().collect();
        let inside = |p: Pos| chunks.contains(&p.map(|c| c.div_euclid(coord(CHUNK_SIZE))));
        self.fluid.due.retain(|(_, p)| !inside(*p));
        self.flood.retain(|p| !inside(p));
        self.fall.gravity.forget(&chunks);
        self.fall.support.forget(&chunks);
        self.fall
            .handed
            .retain(|k| !inside(crate::fall::pos_of(*k)));
        self.fall
            .grid_only
            .retain(|k| !inside(crate::fall::pos_of(*k)));
        self.fall
            .defer_counts
            .retain(|k, _| !inside(crate::fall::pos_of(*k)));
    }

    /// 旧档首次打开：没有独立的物理存档，从已加载区块按坐标重建。
    /// 时钟从 `now_ms` 起；流体按区块载入规则排队，重力方块与需支撑方块逐格排队。
    pub fn rebuild_from_loaded(now_ms: u64, view: &dyn PhysicsRead, chunks: &[Pos]) -> Self {
        let mut state = Self::at(now_ms);
        state.adopt_chunks(view, chunks);
        state
    }

    /// 把这些区块里的待查项按坐标并入队列：流体同区块载入，重力方块与需支撑方块逐格排队。
    /// 旧档首次打开的会话里，区块是陆续载入的，宿主每载入一块就并入一块；
    /// 一次传入多块与逐块传入的结果相同。
    pub fn adopt_chunks(&mut self, view: &dyn PhysicsRead, chunks: &[Pos]) {
        let cells = Cells::new(view);
        let reg = view.registry();
        let mut sorted = chunks.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        for chunk in sorted {
            if let Some(s) = &mut self.structural {
                s.loaded(chunk);
            }
            self.fluid.notify_chunk(&cells, chunk, self.fluid_steps);
            // 本块的粉末在下方逐格排队，只需唤醒已载入邻块里的粉末。
            crate::water_contact::enqueue_chunk_seams(&mut self.fall.support, &cells, chunk, false);
            let wanted = |b| reg.def(b).is_some_and(|d| d.falling || d.needs_support);
            if !cells.chunk_may_have(chunk, wanted) {
                continue;
            }
            let o = chunk.map(|c| c * coord(CHUNK_SIZE));
            cells.each_block(chunk, &mut |i, b| {
                let Some(def) = reg.def(b).filter(|d| d.falling || d.needs_support) else {
                    return;
                };
                let i = i as i32;
                let key = key_of([
                    o[0] + coord(i % CHUNK_SIZE),
                    o[1] + coord(i / CHUNK_SIZE / CHUNK_SIZE),
                    o[2] + coord(i / CHUNK_SIZE % CHUNK_SIZE),
                ]);
                if def.falling {
                    self.fall.gravity.insert(key);
                }
                if def.needs_support || cells.water_contact_product(b).is_some() {
                    self.fall.support.insert(key);
                }
            });
        }
    }
}
