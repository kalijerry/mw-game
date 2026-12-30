//! 只记已经确认的建造格，真实区块上屏时把远景网格撤下。

mod mesh;
#[cfg(test)]
mod tests;

use super::draw::{SpaceDraws, SpaceFrame};
use glam::{DQuat, DVec3};
use mw_scene::voxel::{Placement, SpaceId};
use mw_stream::{ChunkStreamer, SlotMap};
use mw_world::{BlockId, BlockRegistry, Chunk, ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 巨构、小村和前沿地标之后的一段编号。区块被淘汰后可以复用。
const FIRST_ID: u32 = (3 << 30) + (3 << 28);
const MAX_CHUNKS: usize = 256;
const MAX_CELLS: usize = 16_384;
const HALF: f64 = CHUNK_SIZE as f64 / 2.;

struct KnownChunk {
    cells: BTreeMap<usize, BlockId>,
    id: SpaceId,
    touched: u64,
    dirty: bool,
    uploaded: bool,
}

#[derive(Default)]
pub(crate) struct BuildSilhouettes {
    chunks: BTreeMap<ChunkPos, KnownChunk>,
    free: Vec<SpaceId>,
    gone: BTreeSet<SpaceId>,
    cells: usize,
    clock: u64,
    revision: u64,
}

fn building_block(registry: &dyn BlockRegistry, id: BlockId) -> bool {
    registry.is_solid(id) && registry.is_visible(id) && !registry.is_liquid(id)
}

fn matches_placement(registry: &dyn BlockRegistry, predicted: BlockId, actual: BlockId) -> bool {
    if actual == predicted {
        return true;
    }
    let family = |id| registry.def(id)?.state.map(|s| s.first);
    family(predicted).is_some_and(|first| family(actual) == Some(first))
}

impl BuildSilhouettes {
    /// 快照先于客户端预测层。只用确认过的放置开新记录，其余已知格照权威快照更新或清除。
    pub(crate) fn reconcile(
        &mut self,
        pos: ChunkPos,
        snapshot: &Chunk,
        registry: &dyn BlockRegistry,
        placements: impl Iterator<Item = (LocalPos, BlockId, BlockId)>,
    ) {
        self.clock += 1;
        if let Some(known) = self.chunks.get_mut(&pos) {
            let before = known.cells.len();
            let mut changed = false;
            known.cells.retain(|&index, id| {
                let actual = snapshot.get(LocalPos::from_index(index));
                changed |= actual != *id;
                *id = actual;
                building_block(registry, actual)
            });
            self.cells -= before - known.cells.len();
            if changed {
                known.touched = self.clock;
                known.dirty = true;
            }
        }

        for (local, predicted, previous) in placements {
            let actual = snapshot.get(local);
            if actual == previous
                || !building_block(registry, actual)
                || !matches_placement(registry, predicted, actual)
            {
                continue;
            }
            let next_id = FIRST_ID + self.chunks.len() as u32;
            let known = self.chunks.entry(pos).or_insert_with(|| {
                let id = self.free.pop().unwrap_or(SpaceId(next_id));
                KnownChunk {
                    cells: BTreeMap::new(),
                    id,
                    touched: self.clock,
                    dirty: true,
                    uploaded: false,
                }
            });
            let previous = known.cells.insert(local.index(), actual);
            if previous.is_none() {
                self.cells += 1;
            }
            if previous != Some(actual) {
                known.touched = self.clock;
                known.dirty = true;
            }
        }
        if self.chunks.get(&pos).is_some_and(|c| c.cells.is_empty()) {
            self.remove(pos);
        }
        while self.chunks.len() > MAX_CHUNKS || self.cells > MAX_CELLS {
            let oldest = self.chunks.iter().min_by_key(|(_, known)| known.touched);
            if let Some((&oldest, _)) = oldest {
                self.remove(oldest);
            }
        }
    }

    fn remove(&mut self, pos: ChunkPos) {
        if let Some(known) = self.chunks.remove(&pos) {
            self.cells -= known.cells.len();
            self.free.push(known.id);
            if known.uploaded {
                self.gone.insert(known.id);
            }
        }
    }

    pub(super) fn withdraw(&mut self) -> Vec<SpaceId> {
        let mut gone = std::mem::take(&mut self.gone);
        for known in self.chunks.values_mut() {
            if std::mem::take(&mut known.uploaded) {
                gone.insert(known.id);
            }
        }
        gone.into_iter().collect()
    }

    pub(crate) fn clear(&mut self) {
        self.gone.extend(
            self.chunks
                .values()
                .filter(|known| known.uploaded)
                .map(|known| known.id),
        );
        self.chunks.clear();
        self.free.clear();
        self.cells = 0;
    }

    pub(super) fn reach(&self, eye: DVec3, sight: f32) -> f32 {
        self.chunks
            .iter()
            .filter(|(_, known)| known.uploaded)
            .map(|(&pos, _)| distance(pos, eye, true) as f32)
            .fold(0.0, f32::max)
            .min(sight)
    }

    /// 每帧至多建一块。优先交付离镜头最近的缺段，真网格与轮廓在同一次提交里交接。
    pub(super) fn draw(
        &mut self,
        eye: DVec3,
        sight: f32,
        streamer: &ChunkStreamer,
        registry: &dyn BlockRegistry,
        slots: &SlotMap,
        out: &mut SpaceDraws,
    ) {
        let mut next: Option<(f64, ChunkPos)> = None;
        for (&pos, known) in &mut self.chunks {
            let dist = distance(pos, eye, false);
            let visible = dist < f64::from(sight) && !streamer.draws(pos);
            if (!visible || known.dirty) && std::mem::take(&mut known.uploaded) {
                self.gone.insert(known.id);
            }
            if visible && !known.uploaded && next.is_none_or(|(nearest, _)| dist < nearest) {
                next = Some((dist, pos));
            }
        }
        out.gone.extend(std::mem::take(&mut self.gone));
        if let Some((_, pos)) = next {
            self.revision += 1;
            let known = self.chunks.get_mut(&pos).unwrap();
            let mesh = mesh::build(&known.cells, registry, slots, self.revision);
            known.dirty = false;
            known.uploaded = true;
            out.frames.push(SpaceFrame {
                id: known.id,
                place: Placement {
                    at: corner(pos),
                    turn: DQuat::IDENTITY,
                },
                cut: true,
                hidden: false,
                bend: None,
                meshes: vec![mesh],
                removed: Vec::new(),
            });
        }
    }
}

fn corner(pos: ChunkPos) -> DVec3 {
    let p = pos.origin();
    DVec3::new(p.x as f64, p.y as f64, p.z as f64)
}

fn distance(pos: ChunkPos, eye: DVec3, far: bool) -> f64 {
    let from_center = (eye - corner(pos) - DVec3::splat(HALF)).abs();
    if far {
        (from_center + DVec3::splat(HALF)).length()
    } else {
        (from_center - DVec3::splat(HALF)).max(DVec3::ZERO).length()
    }
}
