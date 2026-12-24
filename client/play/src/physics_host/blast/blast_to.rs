//! 从 `blast` 拆出：`blast_to`、`ignite_charges`、`set_blast_speed` 等。

use super::*;

impl Frame<'_> {
    /// 把爆炸推进到 `to`，写进世界并留下掉落。返回有没有炸到东西。
    pub(super) fn blast_to(&mut self, to: u64) -> bool {
        let Physics {
            state: physics,
            own,
            blast,
            ..
        } = &mut *self.physics;
        blast.prepare(self.registry);
        let mut any = false;
        let ground = Ground {
            world: self.streamer.world(),
            rules: &blast.rules,
        };
        let steps = blast.state.advance(&ground, to);
        self.times.lap("blast.wave");
        let survival = self.survival.as_ref();
        let drops = survival.is_some_and(|s| s.mode == Mode::Survival);
        for blown in steps {
            any = true;
            blast.booms.record(&blown.fired);
            let world = self.streamer.world_mut();
            let (air, spoils) = blast.rules.wreck(
                &blown,
                |p| world.block(BlockPos::new(p[0], p[1], p[2])),
                |b| self.bindings.drop_of(b).filter(|_| drops).map(|i| i.0),
            );
            let mut edits: BTreeMap<ChunkPos, Vec<(LocalPos, BlockId)>> = BTreeMap::new();
            for &p in &air {
                let at = BlockPos::new(p[0], p[1], p[2]);
                edits.entry(at.chunk()).or_default().push((at.local(), AIR));
            }
            arm(world, self.registry, &blown.armed, &mut edits);
            for (chunk, cells) in edits {
                world.edit_chunk(chunk, &cells, self.registry);
            }
            own.extend(air.iter().map(|&p| (p, AIR)));
            let cells = Cells {
                world,
                reg: self.registry,
            };
            physics.notify_changed_many(&cells, &air);
            physics.flood_after_blast(&cells, &air, coord(mw_worldgen::terrain::SEA_LEVEL as i32));
            if let Some(s) = survival.filter(|_| drops) {
                let max = |item| crate::dropped::max_stack_or(s.items, item);
                for (p, item, count) in spoils.piles(max) {
                    self.drops.push(Dropped {
                        pos: BlockPos::new(p[0], p[1], p[2]),
                        items: vec![(item, count)],
                        data_items: Vec::new(),
                        fluids: Vec::new(),
                    });
                }
            }
        }
        // 坑一次换上，看不出区块边界。
        if any {
            self.streamer.swap_together();
        }
        any
    }
}

impl VoxelGame {
    /// 点燃这些位置上的炸药，`fuse_ms` 游戏毫秒后起爆，返回新点着的个数。
    /// 不是炸药或已经点着的位置忽略。信号电路与管理工具走这里，一次可以传上万个。
    pub fn ignite_charges(&mut self, sites: &[[Coord; 3]], fuse_ms: u64) -> usize {
        let world = self.dim.streamer.world();
        let blast = &mut self.dim.physics.blast;
        blast.ignite(world, &self.registry, sites, fuse_ms)
    }

    /// 设定本维度连锁爆炸每秒往外传多少格，随存档保存。
    pub fn set_blast_speed(&mut self, cells_per_second: u16) {
        self.dim.physics.blast.state.set_speed(cells_per_second);
    }

    /// 覆盖联机或新版单机收到的附近引信列表（按先到期排序）。
    pub fn set_remote_fuses(&mut self, fuses: &[([Coord; 3], u64)]) {
        self.dim.physics.blast.remote_fuses.clear();
        self.dim.physics.blast.remote_fuses.extend_from_slice(fuses);
    }

    /// 换维或清空远端场景时丢弃旧维度的引信列表。
    pub(crate) fn clear_remote_fuses(&mut self) {
        self.dim.physics.blast.remote_fuses.clear();
    }

    /// 正在烧的引信里最先到头的 `most` 根：炸药的位置和还剩几游戏毫秒。
    /// 联机与新版单机显示服务端下发的引信列表，旧本地模式直接读本地爆炸状态。
    pub fn fuses(&self, most: usize) -> Vec<(CellVec, u64)> {
        if self.remote_edits.is_some() {
            return self
                .dim
                .physics
                .blast
                .remote_fuses
                .iter()
                .take(most)
                .map(|&(p, t)| (p.into(), t))
                .collect();
        }
        let soonest = self.dim.physics.blast.state.soonest();
        soonest.take(most).map(|(p, t)| (p.into(), t)).collect()
    }

    /// 还有没有点着的炸药或没传完的冲击波。
    pub fn blast_active(&self) -> bool {
        !self.dim.physics.blast.state.is_idle()
    }
}
