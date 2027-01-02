//! 区块上传预算与近景优先队列。定期提拔最老项防止远景饿死，避免漏块。
use super::world::{Key, Resident};
use glam::DVec3;
use mw_scene::{
    delivery::MeshVersion,
    voxel::{ChunkMesh, Placement, SpaceId},
};
use std::collections::BTreeMap;

/// 单帧区块上传预算。超过预算的区块保留在队列中于后续帧按距离交付。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct UploadBudget {
    pub max_chunks: usize,
    pub max_bytes: usize,
    /// 每隔多少次排空优先提拔一个等待最久的区块，0 表示关闭防饿死提拔。
    pub oldest_every: u8,
}

impl UploadBudget {
    pub const fn unlimited() -> Self {
        Self {
            max_chunks: usize::MAX,
            max_bytes: usize::MAX,
            oldest_every: 0,
        }
    }

    pub const fn default_budget() -> Self {
        Self {
            max_chunks: 24,
            max_bytes: 2 * 1024 * 1024,
            oldest_every: 4,
        }
    }

    pub fn is_unlimited(self) -> bool {
        self.max_chunks == usize::MAX && self.max_bytes == usize::MAX
    }

    /// 读取 `MW_NATIVE_UPLOAD_BUDGET`、`MW_NATIVE_UPLOAD_BUDGET_KB` 与 `MW_NATIVE_UPLOAD_BUDGET_CHUNKS`。
    /// 默认不限预算；显式设 `MW_NATIVE_UPLOAD_BUDGET=1` 或指定上限时启用近景优先预算队列，设为 `0` 时关闭。
    pub fn from_env() -> Self {
        let on = std::env::var("MW_NATIVE_UPLOAD_BUDGET").ok();
        let kb = std::env::var("MW_NATIVE_UPLOAD_BUDGET_KB")
            .ok()
            .and_then(|s| s.parse::<usize>().ok());
        let chunks = std::env::var("MW_NATIVE_UPLOAD_BUDGET_CHUNKS")
            .ok()
            .and_then(|s| s.parse::<usize>().ok());
        if on.as_deref() == Some("0") || kb == Some(0) || chunks == Some(0) {
            return Self::unlimited();
        }
        if kb.is_some() || chunks.is_some() {
            return Self {
                max_chunks: chunks.unwrap_or(usize::MAX),
                max_bytes: kb.map_or(usize::MAX, |k| k.saturating_mul(1024)),
                oldest_every: 4,
            };
        }
        if on.as_deref() == Some("1") {
            return Self::default_budget();
        }
        Self::unlimited()
    }
}

pub(super) fn estimate_mesh_bytes(mesh: &ChunkMesh, in_place: bool) -> usize {
    let parts = [&mesh.opaque, &mesh.translucent];
    let verts: usize = parts
        .iter()
        .map(|p| p.vertices.len().saturating_mul(20))
        .sum();
    if in_place {
        verts
    } else {
        let idx: usize = parts
            .iter()
            .map(|p| p.indices.len().saturating_mul(4))
            .sum();
        verts.saturating_add(idx)
    }
}

pub(super) struct QueuedUpload {
    pub key: Key,
    pub mesh: ChunkMesh,
    pub version: MeshVersion,
    pub enqueued_tick: u64,
}

impl QueuedUpload {
    pub fn estimated_bytes(&self, in_place: bool) -> usize {
        estimate_mesh_bytes(&self.mesh, in_place)
    }
}

fn dist2(eye: DVec3, key: Key, spaces: &BTreeMap<SpaceId, Option<Placement>>) -> f64 {
    let local = DVec3::from(key.1.map(|c| c as f64 * 16.0 + 8.0));
    let world = match key.0 {
        None => local,
        Some(id) => match spaces.get(&id) {
            Some(Some(place)) => place.at + place.turn * local,
            _ => return f64::INFINITY,
        },
    };
    let d = world - eye;
    d.length_squared()
}

/// 待上传区块队列。重复更新合并时保留先前的 `geometry` 标记与入队时间。
#[derive(Default)]
pub(super) struct UploadQueue {
    pending: BTreeMap<Key, QueuedUpload>,
    tick: u64,
    drains: u64,
}

impl UploadQueue {
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.pending.len()
    }

    pub fn version_of(&self, key: &Key) -> Option<MeshVersion> {
        self.pending.get(key).map(|q| q.version)
    }

    pub fn advance_tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
    }

    pub fn enqueue(&mut self, key: Key, mesh: ChunkMesh, mut version: MeshVersion) {
        let enqueued_tick = if let Some(prev) = self.pending.get(&key) {
            // 仅光照更新不得覆盖仍未交付的几何重建标记。
            version.geometry |= prev.version.geometry;
            prev.enqueued_tick
        } else {
            self.tick
        };
        self.pending.insert(
            key,
            QueuedUpload {
                key,
                mesh,
                version,
                enqueued_tick,
            },
        );
    }

    pub fn cancel(&mut self, key: &Key) {
        self.pending.remove(key);
    }

    pub fn cancel_space(&mut self, id: SpaceId) {
        self.pending.retain(|k, _| k.0 != Some(id));
    }

    pub fn clear(&mut self) {
        self.pending.clear();
    }

    pub fn take_batch(
        &mut self,
        eye: DVec3,
        spaces: &BTreeMap<SpaceId, Option<Placement>>,
        resident: &BTreeMap<Key, Resident>,
        budget: UploadBudget,
        unlimited: bool,
    ) -> Vec<QueuedUpload> {
        if self.pending.is_empty() {
            return Vec::new();
        }
        self.drains = self.drains.wrapping_add(1);
        if unlimited || budget.is_unlimited() {
            return std::mem::take(&mut self.pending).into_values().collect();
        }

        let mut candidates: Vec<(Key, f64, u64, usize)> = self
            .pending
            .values()
            .map(|q| {
                let in_place = !q.version.geometry
                    && resident.get(&q.key).is_some_and(|r| {
                        let parts = [&q.mesh.opaque, &q.mesh.translucent];
                        r.parts.iter().zip(parts).all(|(s, p)| {
                            s.vertex.len as usize == 5 * p.vertices.len()
                                && s.index.len as usize == p.indices.len()
                        })
                    });
                (
                    q.key,
                    dist2(eye, q.key, spaces),
                    q.enqueued_tick,
                    q.estimated_bytes(in_place),
                )
            })
            .collect();

        let mut chosen = Vec::new();
        let mut used_bytes = 0usize;

        if budget.oldest_every > 0 && self.drains.is_multiple_of(u64::from(budget.oldest_every)) {
            if let Some(pos) = candidates
                .iter()
                .enumerate()
                .min_by(|a, b| {
                    a.1 .2
                        .cmp(&b.1 .2)
                        .then_with(|| a.1 .1.total_cmp(&b.1 .1))
                        .then_with(|| a.1 .0.cmp(&b.1 .0))
                })
                .map(|(i, _)| i)
            {
                let (key, _, _, est) = candidates.swap_remove(pos);
                chosen.push(key);
                used_bytes = used_bytes.saturating_add(est);
            }
        }

        candidates.sort_by(|a, b| {
            a.1.total_cmp(&b.1)
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.0.cmp(&b.0))
        });

        for (key, _, _, est) in candidates {
            if chosen.is_empty()
                || (chosen.len() < budget.max_chunks
                    && used_bytes.saturating_add(est) <= budget.max_bytes)
            {
                chosen.push(key);
                used_bytes = used_bytes.saturating_add(est);
            }
            if chosen.len() >= budget.max_chunks && !chosen.is_empty() {
                break;
            }
        }

        chosen
            .into_iter()
            .filter_map(|k| self.pending.remove(&k))
            .collect()
    }
}
