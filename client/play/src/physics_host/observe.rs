//! 从 `physics_host` 拆出：`observe`、`physics`、`physics_to`。

use super::*;

impl Physics {
    /// 吸收这一帧的世界事件。
    pub(super) fn observe(&mut self, world: &World, reg: &Registry, events: &[WorldEvent]) {
        let view = Cells { world, reg };
        let own = std::mem::take(&mut self.own);
        // 相邻的方块变化攒成一批，遇到区块装卸先交出去，次序不变。
        let mut changed = Vec::new();
        for e in events {
            if let WorldEvent::BlockChanged { pos, new, .. } = *e {
                let at = [pos.x, pos.y, pos.z];
                if !own.contains(&(at, new)) {
                    changed.push(at);
                }
                continue;
            }
            self.state.notify_changed_many(&view, &changed);
            changed.clear();
            match *e {
                WorldEvent::ChunkLoaded(c) if self.legacy => {
                    self.state.adopt_chunks(&view, &[chunk_of(c)]);
                }
                WorldEvent::ChunkLoaded(c) => self.state.notify_chunk(&view, chunk_of(c)),
                WorldEvent::ChunkUnloaded(c) => self.state.forget_chunks(&[chunk_of(c)]),
                WorldEvent::BlockChanged { .. } => {}
            }
        }
        self.state.notify_changed_many(&view, &changed);
    }
}

impl Frame<'_> {
    /// 吸收这一帧的世界事件，再把物理和爆炸推进到 `time.to`，见 [`Frame::nature`]。
    pub(crate) fn physics(
        &mut self,
        terrain: &mut TerrainState,
        items: &mw_items::ItemRegistry,
        events: &[WorldEvent],
        time: Interval,
    ) -> (Vec<Dropped>, bool) {
        let ph = &mut *self.physics;
        ph.observe(self.streamer.world(), self.registry, events);
        ph.state.skip_to(time.from);
        // 整机缺了一角就整台倒下；蓝图和命令放下的主格在这里补上占位格。
        let fallen = mw_world::body::mend(self.streamer.world_mut(), self.registry, events);
        crate::beds::mend(self.streamer.world_mut(), self.registry, events);
        let mut drops = self.drop_broken(items, fallen);
        let (more, blasted) = self.nature(terrain, items, time);
        drops.extend(more);
        (drops, blasted)
    }

    /// 把物理推进到 `to`，返回碎掉的方块与枯萎树叶变成的物品。
    pub(super) fn physics_to(
        &mut self,
        terrain: &mut TerrainState,
        items: &mw_items::ItemRegistry,
        to: u64,
    ) -> Vec<Dropped> {
        let ph = &mut *self.physics;
        let view = Cells {
            world: self.streamer.world(),
            reg: self.registry,
        };
        let active_chunks = self
            .sim_range
            .map(|range| range.active_pos_set(self.streamer.world().loaded()));
        let proposed = ph.state.advance_in(&view, to, active_chunks.as_ref());
        ph.loose.extend(proposed.loose);
        let mut stage = TerrainStage::default();
        for &(p, b) in &proposed.sets {
            stage.set(p, b);
            ph.own.insert((p, b));
        }
        let world = self.streamer.world_mut();
        let mut writer = WorldWriter {
            world,
            reg: self.registry,
            refused: 0,
        };
        if proposed.sets.len() > BULK_FROM {
            // 灌水这类成片改动按区块整批写，光照与网格各区块只重建一次。
            write_bulk(writer.world, self.registry, &proposed.sets);
        } else {
            mw_mod_terrain::commit(&mut writer, terrain, &stage, to);
            // 物理写的格子不进动作的“本条请求改写”清单。
            terrain.take_changes();
        }
        let broke = proposed.broke.into_iter();
        let mut drops = self.drop_broken(
            items,
            broke.map(|(p, block)| (BlockPos::new(p[0], p[1], p[2]), block)),
        );
        drops.extend(
            self.drop_decayed(
                items,
                proposed
                    .decayed
                    .into_iter()
                    .map(|(p, block)| (BlockPos::new(p[0], p[1], p[2]), block)),
            ),
        );
        drops
    }
}
