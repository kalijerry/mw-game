//! 附着空间合批的纯数据规划：距离迟滞、顶点原点烘焙、单双面拆分与预算记账。
use crate::voxel::batch::BatchPlan;
use crate::voxel::layers::LayerTable;
use crate::voxel::quads::{self, Sides};
use mw_scene::voxel::vertex::VERTEX_BYTES;
use mw_scene::voxel::MeshPart;
use std::collections::BTreeMap;

/// 至少这么多区块才值得合批，小载具仍走常规路径。
pub(super) const BATCH_MIN_CHUNKS: usize = 4;
/// 空间包围盒离镜头达到该距离时启用合批（格），与远景分档起点一致。
pub(super) const BATCH_DISTANCE: f32 = 320.0;
/// 退回逐区块路径前的迟滞比例，避免在分界处来回切换（320 × 0.9 = 288 格）。
pub(super) const BATCH_HOLD: f32 = 0.9;
/// 单个空间合批源顶点数上限（256 Ki 顶点 ≈ 5.2 MiB），避免超大近景大环双倍占内存。
pub(super) const MAX_BATCH_VERTICES: usize = 1 << 18;
/// 允许烘焙进 `f32` 的区块坐标绝对值上限（±65536 区块 = ±1,048,576 格，保持单精度精确）。
pub(super) const MAX_BATCH_COORD: u32 = 1 << 16;

/// 判断给定距离与区块数是否应走合批路径（含迟滞）。
pub(super) fn should_batch(
    distance: f32,
    chunk_count: usize,
    currently_batched: bool,
    eligible: bool,
) -> bool {
    if !eligible || chunk_count < BATCH_MIN_CHUNKS {
        return false;
    }
    let threshold = if currently_batched {
        BATCH_DISTANCE * BATCH_HOLD
    } else {
        BATCH_DISTANCE
    };
    distance >= threshold
}

/// 将单个区块的不透明网格烘焙到空间局部坐标，并按单面/双面拆成两段 20 字节顶点流。
///
/// 双面配对规则与 `facing::arrange` 保持一致；`origins[0]` 恒为零向量，
/// 着色器 `i.pos + origins[0].xyz` 与原 `local_pos + chunk_origin` 逐比特相同。
pub(super) fn bake_opaque(
    key: [i32; 3],
    part: &MeshPart,
    layers: &LayerTable,
) -> Option<(Vec<u8>, Vec<u8>)> {
    if part.is_empty() || !part.is_valid() {
        return None;
    }
    let offset = key.map(|v| (i64::from(v) * 16) as f32);
    let mut front = Vec::new();
    let mut both = Vec::new();
    let mut rest = quads::quads(part).peekable();
    while let Some(quad) = rest.next() {
        let paired = rest
            .next_if(|&back| quads::is_back_of(back, quad))
            .is_some();
        let target = if paired { &mut both } else { &mut front };
        for i in quad {
            let mut v = part.vertices[i as usize];
            v.pos[0] += offset[0];
            v.pos[1] += offset[1];
            v.pos[2] += offset[2];
            v.tile = layers.layer(v.tile);
            target.extend_from_slice(&v.to_bytes());
        }
    }
    Some((front, both))
}

/// 根据合批切片的页号、基顶点以及单面/双面四边形数量生成批计划（`first_instance == 0`）。
pub(super) fn merge_plan(
    page: u32,
    base_vertex: u32,
    front_quads: u32,
    both_quads: u32,
) -> BatchPlan {
    let mut plan = BatchPlan::default();
    if front_quads > 0 {
        for cmd in quads::commands(base_vertex, 0..front_quads, Sides::Front, 0) {
            plan.push(page, cmd);
        }
    }
    if both_quads > 0 {
        let end = front_quads + both_quads;
        for cmd in quads::commands(base_vertex, front_quads..end, Sides::Both, 0) {
            plan.push(page, cmd);
        }
    }
    plan
}

/// 纯数据记账部分：按区块键保存已烘焙的不透明顶点源，受预算与坐标范围保护。
#[derive(Default)]
pub(super) struct BatchSources {
    chunks: BTreeMap<[i32; 3], (Vec<u8>, Vec<u8>)>,
    vertices: usize,
    over_budget: bool,
    dirty: bool,
}

impl BatchSources {
    pub fn is_eligible(&self) -> bool {
        !self.over_budget && !self.chunks.is_empty()
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    #[cfg(test)]
    pub fn vertex_count(&self) -> usize {
        self.vertices
    }

    #[cfg(test)]
    pub fn is_over_budget(&self) -> bool {
        self.over_budget
    }

    pub fn insert(&mut self, key: [i32; 3], part: &MeshPart, layers: &LayerTable) {
        self.remove(key, false);
        if self.over_budget {
            return;
        }
        if key.iter().any(|&k| k.unsigned_abs() > MAX_BATCH_COORD) {
            self.trip_budget();
            return;
        }
        let Some((front, both)) = bake_opaque(key, part, layers) else {
            return;
        };
        let added = (front.len() + both.len()) / VERTEX_BYTES;
        if self.vertices.saturating_add(added) > MAX_BATCH_VERTICES {
            self.trip_budget();
            return;
        }
        self.vertices += added;
        self.chunks.insert(key, (front, both));
        self.dirty = true;
    }

    pub fn remove(&mut self, key: [i32; 3], table_empty: bool) {
        if let Some((front, both)) = self.chunks.remove(&key) {
            let removed = (front.len() + both.len()) / VERTEX_BYTES;
            self.vertices = self.vertices.saturating_sub(removed);
            self.dirty = true;
        }
        if table_empty {
            self.over_budget = false;
            self.dirty = true;
        }
    }

    /// 合并所有区块顶点（先单面、后双面），返回字节流和 `(front_quads, both_quads)`。
    pub fn build_merged(&mut self) -> (Vec<u8>, u32, u32) {
        let mut front_bytes = 0usize;
        let mut both_bytes = 0usize;
        for (front, both) in self.chunks.values() {
            front_bytes += front.len();
            both_bytes += both.len();
        }
        let mut merged = Vec::with_capacity(front_bytes + both_bytes);
        for (front, _) in self.chunks.values() {
            merged.extend_from_slice(front);
        }
        for (_, both) in self.chunks.values() {
            merged.extend_from_slice(both);
        }
        self.dirty = false;
        let quad_bytes = VERTEX_BYTES * quads::CORNERS as usize;
        (
            merged,
            (front_bytes / quad_bytes) as u32,
            (both_bytes / quad_bytes) as u32,
        )
    }

    fn trip_budget(&mut self) {
        self.chunks.clear();
        self.vertices = 0;
        self.over_budget = true;
        self.dirty = true;
    }
}
