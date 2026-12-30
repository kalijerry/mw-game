//! 按方块种类记位置的小索引：方块一变就更新，区块载入时对账。

use super::skeleton::chunk_span;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos};
use std::collections::BTreeMap;

pub(super) struct Marks<K> {
    pub(super) kinds: BTreeMap<BlockId, K>,
    pub(super) at: BTreeMap<BlockPos, K>,
}

impl<K> Default for Marks<K> {
    fn default() -> Self {
        Self {
            kinds: BTreeMap::new(),
            at: BTreeMap::new(),
        }
    }
}

impl<K: Copy + PartialEq> Marks<K> {
    pub(super) fn is_part(&self, block: BlockId) -> bool {
        self.kinds.contains_key(&block)
    }

    /// 让发光等变体和原方块算同一种。返回原方块是否登记过。
    pub(super) fn alias(&mut self, base: BlockId, variant: BlockId) -> bool {
        let kind = self.kinds.get(&base).copied();
        if let Some(kind) = kind {
            self.kinds.insert(variant, kind);
        }
        kind.is_some()
    }

    pub(super) fn set(&mut self, pos: BlockPos, block: BlockId) -> bool {
        match self.kinds.get(&block) {
            Some(&kind) => self.at.insert(pos, kind) != Some(kind),
            None => self.at.remove(&pos).is_some(),
        }
    }

    pub(super) fn reconcile(&mut self, c: ChunkPos, chunk: &Chunk) -> bool {
        if self.kinds.is_empty() {
            return false;
        }
        let stale: Vec<BlockPos> = self
            .at
            .range(chunk_span(c))
            .map(|(&p, _)| p)
            .filter(|p| p.chunk() == c)
            .collect();
        let has = chunk.palette().iter().any(|b| self.kinds.contains_key(b));
        if !has && stale.is_empty() {
            return false;
        }
        let origin = c.origin();
        let mut found = BTreeMap::new();
        if has {
            chunk.for_each_matching(
                |b| self.kinds.contains_key(&b),
                |l, b| {
                    let pos = origin.offset([l.x.into(), l.y.into(), l.z.into()]);
                    found.insert(pos, self.kinds[&b]);
                },
            );
        }
        let mut changed = false;
        for p in stale.into_iter().filter(|p| !found.contains_key(p)) {
            changed |= self.at.remove(&p).is_some();
        }
        for (p, kind) in found {
            changed |= self.at.insert(p, kind) != Some(kind);
        }
        changed
    }
}
