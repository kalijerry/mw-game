//! 从 `world` 拆出：`set_block_with`、`insert_chunk`、`remove_chunk` 等。

use super::*;

impl World {
    /// 按注册表光学属性精确标脏并写入方块，返回旧值。区块未加载时返回 `None` 且不改动。
    /// 内容变化时始终发出事件、标网格脏并记录修改；仅当 `(is_opaque, emission, light_filter)`
    /// 三者任一变化时，才标记光照脏并递增光照修订号。
    ///
    /// 自动含水约定：
    /// - 在水类源方块上放置可含水方块时，自动写入伴生水源；
    /// - 用 `AIR` 破坏含水方块时，恢复原伴生水源并清除伴生表；
    /// - 替换为另一可含水方块时保留伴生水源，替换为非可含水方块或流体时清除。
    pub fn set_block_with(
        &mut self,
        pos: BlockPos,
        id: BlockId,
        registry: &dyn BlockRegistry,
    ) -> Option<BlockId> {
        let prev = self.chunks.get(&pos.chunk())?.get(pos.local());
        let prev_wl = crate::waterlog::lookup(self.waterlog.get(&pos.chunk()), pos);
        let (target, next_wl) = if id == AIR {
            match prev_wl.and_then(|f| registry.fluid_block(f.kind, f.level)) {
                Some(water) => (water, None),
                None => (AIR, None),
            }
        } else if prev != id && prev_wl.is_some() {
            if let Some(f) = prev_wl.filter(|&f| registry.can_waterlog(id, f)) {
                (id, Some(f))
            } else {
                (id, None)
            }
        } else if prev != id && prev_wl.is_none() {
            let auto = crate::waterlog::water_source_of(registry, prev)
                .filter(|&f| registry.can_waterlog(id, f));
            (id, auto)
        } else {
            (id, prev_wl)
        };
        if prev != AIR && prev != target && !self.may_edit(pos) {
            return None;
        }
        if prev == target && prev_wl == next_wl {
            return Some(prev);
        }
        let opt = |b, wl: Option<crate::fluid_def::FluidInfo>| {
            let (fe, ff) = wl
                .and_then(|f| registry.fluid_kind(f.kind))
                .map_or((0, 0), |k| (k.emission, k.light_filter));
            (
                registry.is_opaque(b),
                registry.emission(b).max(fe),
                registry.light_filter(b).max(ff),
            )
        };
        let old = self.write_block_keeping_waterlog(
            pos,
            target,
            opt(prev, prev_wl) != opt(target, next_wl),
        )?;
        match next_wl {
            Some(f) if prev_wl != Some(f) => self.set_waterlog_raw(pos, f),
            None if prev_wl.is_some() => self.clear_waterlog_raw(pos),
            _ => {}
        }
        if old != target && crate::bulk_edit::recoloured(registry, old, target) {
            for n in pos.chunk().neighbors26() {
                self.mark_mesh_dirty(n);
            }
        }
        Some(old)
    }

    /// 放入整块区块（新生成或从存档读出）。同一位置已有区块时替换。
    /// 存放时收拢相同的行（[`Chunk::condense`]），首次写入时自动展开。
    pub fn insert_chunk(&mut self, pos: ChunkPos, mut chunk: Chunk) {
        chunk.condense();
        if self.chunks.insert(pos, Arc::new(chunk)).is_none() {
            self.loaded_stamp = None;
        }
        self.lit.remove(&pos);
        self.bump_light_revision(pos);
        self.events.push(WorldEvent::ChunkLoaded(pos));
        self.dirty.insert(pos);
        self.light_dirty.insert(pos);
        // 新区块会改变邻居边界的遮挡和环境遮蔽，棱角相邻的区块也采样到它，全部需重建。
        for n in pos.neighbors26() {
            if self.chunks.contains_key(&n) {
                self.dirty.insert(n);
            }
        }
    }

    /// 移出区块并交还内容，供调用方保存。
    pub fn remove_chunk(&mut self, pos: ChunkPos) -> Option<Chunk> {
        let (chunk, _) = self.detach(pos)?;
        self.relight_neighbors(pos);
        Some(chunk)
    }

    /// 成批移出区块。按输入顺序返回实际移出的坐标、内容和移出前的修改标志。
    /// 缺失或重复的位置不会产生额外的返回项或事件。
    pub fn remove_chunks(&mut self, positions: &[ChunkPos]) -> Vec<(ChunkPos, Chunk, bool)> {
        let mut removed = Vec::with_capacity(positions.len().min(self.loaded_count()));
        for &pos in positions {
            if let Some((chunk, modified)) = self.detach(pos) {
                removed.push((pos, chunk, modified));
            }
        }
        // 一起卸载的邻块无需先丢弃编辑基线、排队算光，再立即从队列移除。
        for &(pos, _, _) in &removed {
            self.relight_neighbors(pos);
        }
        removed
    }

    fn detach(&mut self, pos: ChunkPos) -> Option<(Chunk, bool)> {
        let chunk = self.chunks.remove(&pos)?;
        self.loaded_stamp = None;
        self.events.push(WorldEvent::ChunkUnloaded(pos));
        self.dirty.remove(&pos);
        self.light.remove(&pos);
        self.light_rev.remove(&pos);
        self.lit.remove(&pos);
        self.waterlog.remove(&pos);
        let modified = self.modified.remove(&pos);
        self.light_dirty.remove(&pos);
        // 没有快照还抓着它就直接拿走，否则复制一份。
        let chunk = Arc::try_unwrap(chunk).unwrap_or_else(|shared| (*shared).clone());
        Some((chunk, modified))
    }

    fn relight_neighbors(&mut self, pos: ChunkPos) {
        for face in Face::ALL {
            self.mark_light_dirty(pos.neighbor(face));
        }
    }

    /// 把全部已加载区块里的方块编号按 `remap` 换算（读档后、世界开始使用前调用）。
    pub fn remap_blocks(&mut self, remap: &crate::names::IdRemap) {
        for c in self.chunks.values_mut() {
            Arc::make_mut(c).remap_blocks(|b| remap.apply(b));
        }
        self.lit.clear();
        self.dirty.extend(self.chunks.keys().copied());
        self.light_dirty.extend(self.chunks.keys().copied());
    }

    /// 在不影响下一帧事件分派的前提下，查看尚未交给宿主的变更。
    pub fn pending_events(&self) -> &[WorldEvent] {
        &self.events
    }

    /// 取走累积的事件。
    pub fn drain_events(&mut self) -> Vec<WorldEvent> {
        std::mem::take(&mut self.events)
    }

    /// 自上次取走以来被 [`World::set_block`] 改过的已加载区块，供存档用。
    /// 放入或移出区块不算改动；区块被移出时从集合里去掉，要保存请先取走。
    /// 取走的区块顺带重新收拢，之后没有再写入就一直占较小的内存。
    pub fn take_modified(&mut self) -> Vec<ChunkPos> {
        let list: Vec<ChunkPos> = std::mem::take(&mut self.modified).into_iter().collect();
        list.iter().for_each(|&pos| self.condense_chunk(pos));
        list
    }

    /// 区块自上次取走以来是否被改过。
    pub fn is_modified(&self, pos: ChunkPos) -> bool {
        self.modified.contains(&pos)
    }

    /// 取走需要重建网格的区块，按坐标排序，结果与处理顺序无关。
    pub fn take_dirty(&mut self) -> Vec<ChunkPos> {
        std::mem::take(&mut self.dirty).into_iter().collect()
    }
}
