//! 从 `tracker` 拆出：`on_events`、`on_chunk_loaded`、`on_chunks_loaded` 等。

use super::*;

impl Structures {
    /// Apply block changes. Each affected structure is checked once, however many
    /// of its blocks changed. Chunk events are ignored here; pass those to
    /// [`Self::on_chunks_loaded`] and [`Self::on_chunk_unloaded`].
    pub fn on_events(
        &mut self,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
    ) -> Vec<StructureEvent> {
        let mut out = Vec::new();
        let mut dirty: BTreeSet<BlockPos> = BTreeSet::new();
        // Checked against this same world already, so another check cannot differ.
        let mut fresh: BTreeSet<BlockPos> = BTreeSet::new();
        for event in events {
            let WorldEvent::BlockChanged { pos, new, .. } = *event else {
                continue;
            };
            if world.block(pos).is_none() {
                self.memory.amend(pos, new);
            }
            if self.drop_replaced(pos, new, &mut out) {
                dirty.remove(&pos);
                fresh.remove(&pos);
            }
            let reached: Vec<BlockPos> = self.index.reaching(pos).collect();
            self.note_cell(&reached, pos);
            dirty.extend(reached);
            dirty.extend(self.index.missing_near(&self.deferred, pos));
            if self.adopt(world, pos, &mut out) {
                fresh.insert(pos);
            }
        }
        for c in dirty.difference(&fresh) {
            self.recheck(world, *c, &mut out);
        }
        out
    }

    /// One chunk came in: the same as [`Self::on_chunks_loaded`] with just it.
    pub fn on_chunk_loaded(&mut self, world: &dyn BlockAccess, c: ChunkPos) -> Vec<StructureEvent> {
        self.on_chunks_loaded(world, &[c])
    }

    /// Chunks came in. Follows the controllers in them, then rechecks the
    /// structures that reach into them or into a chunk deferred since the last
    /// call, once each. Cells in chunks that are away count as what was last there,
    /// see [`Self::on_chunk_unloaded`]. A controller that is away and was never part
    /// of a formed structure keeps its last result until its chunk returns.
    pub fn on_chunks_loaded(
        &mut self,
        world: &dyn BlockAccess,
        chunks: &[ChunkPos],
    ) -> Vec<StructureEvent> {
        if chunks.is_empty() {
            return Vec::new();
        }
        for &chunk in chunks {
            if world.block(chunk.origin()).is_some() {
                self.memory.forget(chunk);
            }
        }
        let mut stale: BTreeSet<BlockPos> = BTreeSet::new();
        for chunk in std::mem::take(&mut self.deferred).iter().chain(chunks) {
            stale.extend(self.index.touching(*chunk));
            self.note_chunk(*chunk);
        }
        let mut out = Vec::new();
        for &chunk in chunks {
            out.extend(self.scan_chunk(world, chunk));
        }
        let mut dirty = Vec::new();
        for c in stale {
            let Some(block) = self.view(world).block(c) else {
                continue;
            };
            if self.drop_replaced(c, block, &mut out) {
                self.adopt(world, c, &mut out);
            } else {
                dirty.push(c);
            }
        }
        for c in dirty {
            self.recheck(world, c, &mut out);
        }
        out
    }

    /// Look through a loaded chunk for controllers not yet followed.
    pub fn scan_chunk(&mut self, world: &dyn BlockAccess, chunk: ChunkPos) -> Vec<StructureEvent> {
        let mut out = Vec::new();
        for pos in find_blocks(world, chunk, |b| self.by_block.contains_key(&b)) {
            self.adopt(world, pos, &mut out);
        }
        out
    }
}
