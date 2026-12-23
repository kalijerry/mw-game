//! 每个宿主独立补读地形流水。流水只筛选候选区块，以本拍最终快照为准。
//! 首次观察、没有流水的整份快照或上次进度太旧时，回退到全表核对。

use super::{TerrainEvent, TerrainLog, TerrainSnapshot};
use mw_world::{Chunk, ChunkPos, Coord};
use std::collections::BTreeMap;

impl TerrainLog {
    fn changes(
        &self,
        cursor: &mut Option<u64>,
        edits: bool,
    ) -> Option<impl Iterator<Item = ChunkPos> + '_> {
        let prev = cursor.replace(self.end())?;
        if self.end() == 0 {
            return None;
        }
        Some(self.since(prev)?.filter_map(move |event| match event {
            TerrainEvent::Mounted(c) | TerrainEvent::Dropped(c) => Some(c),
            TerrainEvent::Edited { at, .. } => edits.then(|| at.chunk()),
        }))
    }
}

impl TerrainSnapshot {
    /// 对照本拍与上次观察时的驻留集。两次观察之间同址卸掉又装回，不重复通知。
    pub(in crate::authority) fn residency_changes(
        &self,
        cursor: &mut Option<u64>,
        previous: impl Iterator<Item = ChunkPos> + Clone,
        had: impl Fn(ChunkPos) -> bool,
    ) -> (Vec<ChunkPos>, Vec<ChunkPos>) {
        let mut gone = Vec::new();
        let mut fresh = Vec::new();
        if let Some(changes) = self.log.changes(cursor, false) {
            let mut changed: Vec<_> = changes.collect();
            changed.sort_unstable();
            changed.dedup();
            for c in changed {
                match (had(c), self.chunks.contains_key(&c)) {
                    (true, false) => gone.push(c),
                    (false, true) => fresh.push(c),
                    _ => {}
                }
            }
        } else if !previous.clone().eq(self.chunks.keys().copied()) {
            gone.extend(previous.filter(|c| !self.chunks.contains_key(c)));
            fresh.extend(self.chunks.keys().copied().filter(|&c| !had(c)));
        }
        (gone, fresh)
    }

    /// 工厂和战斗都保留已卸载区块的修订。挂载的天然区块没有修订，也必须逐块交付。
    /// 每维度的区块修订只增不删，工厂镜像保留已登记地形。重建镜像时也要重置游标。
    /// 另核对全部有修订的坐标，覆盖原地重放和没有逐格流水的修订变化。
    pub(in crate::authority) fn stale_chunks(
        &self,
        cursor: &mut Option<u64>,
        seen: &BTreeMap<ChunkPos, u64>,
        revs: &BTreeMap<[Coord; 3], u64>,
    ) -> Vec<(ChunkPos, &Chunk, u64)> {
        let stale = |c: ChunkPos, chunk| {
            let rev = revs.get(&[c.x, c.y, c.z]).copied().unwrap_or(0);
            (seen.get(&c) != Some(&rev)).then_some((c, chunk, rev))
        };
        let changes = self.log.changes(cursor, false);
        // 长期开服时，历史改动的区块可能比当前驻留的还多。
        if let Some(changes) = changes.filter(|_| revs.len() < self.chunks.len()) {
            let mut keys: Vec<_> = changes.collect();
            keys.extend(revs.iter().filter_map(|(&[x, y, z], rev)| {
                let c = ChunkPos::new(x, y, z);
                (seen.get(&c) != Some(rev)).then_some(c)
            }));
            keys.sort_unstable();
            keys.dedup();
            return keys
                .into_iter()
                .filter_map(|c| stale(c, self.chunks.get(&c)?))
                .collect();
        }
        self.chunks
            .iter()
            .filter_map(|(&c, chunk)| stale(c, chunk))
            .collect()
    }

    /// 掉落物碰撞场保留全部驻留区块，同一块改过多次也只复制一次最终内容。
    pub(in crate::authority) fn sync_chunks(
        &self,
        cursor: &mut Option<u64>,
        chunks: &mut BTreeMap<ChunkPos, Chunk>,
    ) {
        let Some(changes) = self.log.changes(cursor, true) else {
            chunks.clone_from(&self.chunks);
            return;
        };
        let mut changed: Vec<_> = changes.collect();
        changed.sort_unstable();
        changed.dedup();
        for c in changed {
            if let Some(chunk) = self.chunks.get(&c) {
                chunks.insert(c, chunk.clone());
            } else {
                chunks.remove(&c);
            }
        }
    }
}

#[cfg(test)]
mod tests;
