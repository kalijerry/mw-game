//! Chunk storage inside the renderer: upload by revision, removal, counts.
use super::arena::{Arena, Slice};
use super::chunk_table::GpuChunk;
use super::facing::{self, FaceGroups};
use super::layers::LayerTable;
use super::movers::Which;
use super::quads::quads;
use super::shadow_cache::ShadowCache;
use super::stats::VoxelStats;
use super::upload_trace::{Phase, UploadTrace};
use super::water::Liquids;
use super::VoxelRenderer;
use mw_scene::voxel::{ChunkMesh, Frustum, MeshPart};
use std::borrow::Cow;
use std::collections::HashSet;
use wgpu::*;
mod has_chunks;
#[cfg(test)]
pub(super) use has_chunks::all_drawn_or_culled_in;

/// 区块存储变更事件，统一路由到阴影缓存置脏逻辑。
#[derive(Clone, Copy)]
pub(super) enum ChunkChange {
    Uploaded([i32; 3]),
    Removed([i32; 3]),
    Cleared,
}

pub(super) fn apply_shadow_invalidation(cache: &mut ShadowCache, change: ChunkChange) {
    match change {
        ChunkChange::Uploaded(key) | ChunkChange::Removed(key) => cache.mark_chunk_changed(key),
        ChunkChange::Cleared => cache.mark_all_dirty(),
    }
}

/// 同一朝向的半透明面按法线轴从远到近排（`+` 轴升序、`-` 轴降序），水仍排最前。
fn sort_translucent_quads(
    faces: &mut [[u32; 4]],
    part: &MeshPart,
    liquids: &Liquids,
    layers: &LayerTable,
) {
    let key = |q: &[u32; 4]| {
        let v = &part.vertices[q[0] as usize];
        let wet = liquids.is_wet(v, layers);
        let (group, depth) = match v.normal {
            0 => (0u8, v.pos[0]),
            1 => (1, -v.pos[0]),
            2 => (2, v.pos[1]),
            3 => (3, -v.pos[1]),
            4 => (4, v.pos[2]),
            5 => (5, -v.pos[2]),
            _ => (6, 0.0),
        };
        (!wet, group, depth)
    };
    faces.sort_by(|a, b| {
        let (wa, ga, da) = key(a);
        let (wb, gb, db) = key(b);
        wa.cmp(&wb)
            .then(ga.cmp(&gb))
            .then_with(|| da.total_cmp(&db))
    });
}

/// 半透明部分，水排在最前面，其余按法线轴由远到近排。
fn upload_part(
    arena: &mut Arena,
    device: &Device,
    queue: &Queue,
    part: &MeshPart,
    (liquids, layers): (&Liquids, &LayerTable),
    trace: &mut UploadTrace,
) -> Option<Slice> {
    let faces = trace.measure(Phase::Prepare, || {
        if part.is_empty() || !part.is_valid() {
            return None;
        }
        let mut faces: Vec<[u32; 4]> = quads(part).collect();
        sort_translucent_quads(&mut faces, part, liquids, layers);
        Some(faces)
    })?;
    let vertices = faces
        .as_flattened()
        .iter()
        .map(|&i| &part.vertices[i as usize]);
    arena.alloc_vertices(device, queue, layers, vertices, trace)
}

/// 不透明部分先按面朝向排好再上传。
fn upload_opaque(
    arena: &mut Arena,
    device: &Device,
    queue: &Queue,
    part: &MeshPart,
    layers: &LayerTable,
    trace: &mut UploadTrace,
) -> Option<(Slice, FaceGroups)> {
    let (order, faces) = trace.measure(Phase::Prepare, || {
        (!part.is_empty() && part.is_valid()).then(|| facing::arrange(part))
    })?;
    let vertices = order.iter().map(|&i| &part.vertices[i as usize]);
    let slice = arena.alloc_vertices(device, queue, layers, vertices, trace)?;
    Some((slice, faces))
}

/// 归还区块在不透明、半透明两个大缓冲里占的区间。
pub(super) fn release([opaque, translucent]: [&mut Arena; 2], chunk: &GpuChunk) {
    if let Some(s) = &chunk.opaque {
        opaque.free(s);
    }
    if let Some(s) = &chunk.translucent {
        translucent.free(s);
    }
}

impl VoxelRenderer {
    /// 近处、远处两张阴影图各自判断要不要重画。
    fn shadow_changed(&mut self, change: ChunkChange) {
        for layer in &mut self.casters {
            apply_shadow_invalidation(&mut layer.cache, change);
        }
    }

    /// 告诉渲染器哪些贴图是透明液体的，要在上传网格之前说。
    pub fn know_liquids(&mut self, tiles: &[u16]) {
        self.water.liquids.know(tiles, &self.layers);
    }

    /// Adds or replaces chunks whose revision changed; unchanged ones are skipped.
    pub fn upload(&mut self, device: &Device, meshes: &[ChunkMesh]) {
        let mut trace = UploadTrace::new(!meshes.is_empty());
        for m in meshes {
            let Some(key) = self.origin.try_chunk(m.key) else {
                continue;
            };
            let old = self.chunks.get(&key);
            if old.is_some_and(|c| c.revision == m.revision) {
                continue;
            }
            let start = trace.mesh_start();
            let cast_before = old.is_some_and(GpuChunk::sun_caster);
            if let Some(c) = old {
                trace.measure(Phase::Release, || {
                    release([&mut self.arena, &mut self.translucent_arena], c)
                });
            }
            trace.measure(Phase::Water, || {
                self.water.levels.learn(key, &m.translucent)
            });
            let chunk = self.store(device, m, &mut trace);
            // 拆成空区块或只剩水面时，旧影子仍须抹去。
            if cast_before || chunk.sun_caster() {
                self.shadow_changed(ChunkChange::Uploaded(key));
            }
            self.chunks.insert(key, chunk);
            trace.mesh_finished(start, m);
        }
        trace.finish();
    }

    /// 把一个区块的网格放进大缓冲，还没有登记进任何区块表。
    pub(super) fn store(
        &mut self,
        device: &Device,
        m: &ChunkMesh,
        trace: &mut UploadTrace,
    ) -> GpuChunk {
        trace.measure(Phase::Water, || {
            self.water.liquids.learn(&m.translucent, &self.layers)
        });
        let (queue, layers) = (&self.queue, &self.layers);
        let (opaque, faces) =
            upload_opaque(&mut self.arena, device, queue, &m.opaque, layers, trace).unzip();
        GpuChunk {
            revision: m.revision,
            opaque,
            faces: faces.unwrap_or_default(),
            translucent: upload_part(
                &mut self.translucent_arena,
                device,
                queue,
                &m.translucent,
                (&self.water.liquids, layers),
                trace,
            ),
            sheets: trace.measure(Phase::Water, || {
                self.water
                    .liquids
                    .sort(&m.translucent, layers, &self.surfaces.ice)
            }),
            lamps: m.lamps.clone(),
        }
    }

    pub fn remove(&mut self, key: [i64; 3]) {
        if let Some(local) = self.origin.try_chunk(key) {
            self.remove_local(local);
        }
    }

    fn remove_local(&mut self, key: [i32; 3]) {
        self.water.levels.forget(&key);
        if let Some(chunk) = self.chunks.remove(&key) {
            release([&mut self.arena, &mut self.translucent_arena], &chunk);
            if chunk.sun_caster() {
                self.shadow_changed(ChunkChange::Removed(key));
            }
        }
    }

    /// Replaces all dynamic models (dropped items and actors) using the 3-slot
    /// dynamic ring buffer; drawn in a single merged call without touching terrain chunks.
    pub fn set_dynamic(&mut self, device: &Device, meshes: &[ChunkMesh]) {
        let meshes = self.near_origin(meshes);
        self.dynamic
            .upload(device, &self.queue, &meshes, &self.layers);
        self.reflect(Which::Seen, &meshes);
    }

    /// 替换主画面里看不见、但要投影子和出现在倒影里的模型。
    pub fn set_unseen(&mut self, device: &Device, meshes: &[ChunkMesh]) {
        let meshes = self.near_origin(meshes);
        self.unseen
            .upload(device, &self.queue, &meshes, &self.layers);
        self.reflect(Which::Unseen, &meshes);
    }

    /// 只有最高档的反光面会找会动的模型。
    pub(super) fn reflect(&mut self, which: Which, meshes: &[ChunkMesh]) {
        if self.caps().deferred {
            self.movers.take(which, meshes, &self.layers);
        }
    }

    /// 把网格挪到渲染原点附近的坐标里。
    pub(super) fn near_origin<'m>(&self, meshes: &'m [ChunkMesh]) -> Cow<'m, [ChunkMesh]> {
        if self.origin == Default::default() {
            return Cow::Borrowed(meshes);
        }
        let moved = |m: &ChunkMesh| {
            let key = self.origin.try_chunk(m.key)?.map(i64::from);
            Some(ChunkMesh { key, ..m.clone() })
        };
        meshes.iter().filter_map(moved).collect()
    }

    pub fn clear(&mut self) {
        let keys: Vec<_> = self.chunks.keys().to_vec();
        for k in keys {
            self.remove_local(k);
        }
        self.clear_spaces();
        self.dynamic.clear();
        self.unseen.clear();
        self.movers.clear();
        self.parts.clear();
        self.creatures.clear();
        self.sky_override = None;
        self.shadow_changed(ChunkChange::Cleared);
    }
}

#[cfg(test)]
mod tests;
