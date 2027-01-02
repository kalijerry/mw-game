//! 游戏已按版本合并每批增量。这里只保留地址、姿态、灯和提交凭据，不再复制完整世界。
use super::{
    budget::{estimate_mesh_bytes, UploadBudget, UploadQueue},
    geometry::{Geometry, Shape},
    pack::Packer,
};
use glam::DVec3;
use mw_scene::{
    delivery::{Batch, MeshVersion, Stamp},
    voxel::{lamps::Lamp, ChunkMesh, Placement, SpaceId},
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Key = (Option<SpaceId>, [i64; 3]);

pub(super) struct Resident {
    pub version: MeshVersion,
    pub parts: [Shape; 2],
    pub lamps: Vec<Lamp>,
}

pub(super) struct World {
    pub stamp: Stamp,
    pub meshes: BTreeMap<Key, Resident>,
    pub spaces: BTreeMap<SpaceId, Option<Placement>>,
    pub geometry: Geometry,
    pub dirty: bool,
    packer: Packer,
    queue: UploadQueue,
    budget: UploadBudget,
}

impl Default for World {
    fn default() -> Self {
        Self::with_config(Packer::new(1), UploadBudget::unlimited())
    }
}

fn deliveries(batch: &Batch) -> impl Iterator<Item = (Key, &ChunkMesh)> {
    batch
        .changes
        .meshes
        .iter()
        .map(|m| ((None, m.key), m))
        .chain(
            batch
                .changes
                .spaces
                .frames
                .iter()
                .flat_map(|s| s.meshes.iter().map(move |m| ((Some(s.id), m.key), m))),
        )
}

impl World {
    pub fn from_env() -> Self {
        Self::with_config(Packer::from_env(), UploadBudget::from_env())
    }

    pub fn with_config(packer: Packer, budget: UploadBudget) -> Self {
        Self {
            stamp: Stamp::default(),
            meshes: BTreeMap::new(),
            spaces: BTreeMap::new(),
            geometry: Geometry::default(),
            dirty: false,
            packer,
            queue: UploadQueue::default(),
            budget,
        }
    }

    fn accepts(&self, b: &Batch) -> bool {
        if b.stamp < self.stamp
            || b.stamp.world == 0
            || b.stamp.sequence == 0
            || (!b.full
                && (self.stamp.world != b.stamp.world
                    || self.stamp.sequence.checked_add(1) != Some(b.stamp.sequence)))
        {
            return false;
        }
        let changes = &b.changes;
        let mut seen = BTreeSet::new();
        let mut spaces = BTreeSet::new();
        let mut gone: BTreeSet<_> = changes.removed.iter().map(|&k| (None, k)).collect();
        for frame in &changes.spaces.frames {
            if !spaces.insert(frame.id) {
                return false;
            }
            gone.extend(
                frame
                    .removed
                    .iter()
                    .map(|k| (Some(frame.id), k.map(i64::from))),
            );
        }
        let mut versions = b.versions.iter();
        for (k, m) in deliveries(b) {
            let Some(v) = versions.next() else {
                return false;
            };
            if (v.space, v.key) != k
                || v.revision != m.revision
                || v.load == 0
                || v.load > b.stamp.sequence
            {
                return false;
            }
            if !seen.insert(k) || !m.opaque.is_valid() || !m.translucent.is_valid() {
                return false;
            }
            let removed =
                gone.contains(&k) || k.0.is_some_and(|id| changes.spaces.gone.contains(&id));
            let old = self
                .queue
                .version_of(&k)
                .or_else(|| self.meshes.get(&k).map(|r| r.version))
                .filter(|_| self.stamp.world == b.stamp.world);
            if b.full {
                if old.is_some_and(|v0| (v.load, v.revision) < (v0.load, v0.revision)) {
                    return false;
                }
            } else if let Some(old) = old.filter(|_| !removed) {
                if v.load != old.load || v.revision <= old.revision {
                    return false;
                }
            } else if v.load != b.stamp.sequence || !v.geometry {
                return false;
            }
        }
        versions.next().is_none()
    }

    fn drop_key(&mut self, k: Key) {
        self.queue.cancel(&k);
        if let Some(m) = self.meshes.remove(&k) {
            for s in m.parts {
                self.geometry.release(s);
            }
            self.dirty = true;
        }
    }

    #[cfg(test)]
    pub fn apply(&mut self, b: &Batch) -> bool {
        self.apply_at(DVec3::ZERO, b)
    }

    pub fn apply_at(&mut self, eye: DVec3, b: &Batch) -> bool {
        let accepted = {
            mw_telemetry::trace::zone!("upload.chunks.check", b.versions.len());
            self.accepts(b)
        };
        if !accepted {
            return false;
        }
        if b.full {
            self.queue.clear();
            for (_, m) in std::mem::take(&mut self.meshes) {
                for part in m.parts {
                    self.geometry.release(part);
                }
            }
            self.spaces.clear();
            self.dirty = true;
        }
        let c = &b.changes;
        for &key in &c.removed {
            self.drop_key((None, key));
        }
        for &id in &c.spaces.gone {
            self.spaces.remove(&id);
            self.queue.cancel_space(id);
            let keys: Vec<_> = self
                .meshes
                .keys()
                .filter(|k| k.0 == Some(id))
                .copied()
                .collect();
            for k in keys {
                self.drop_key(k);
            }
        }
        for s in &c.spaces.frames {
            let placement = (!s.hidden).then_some(s.place);
            self.dirty |= self.spaces.insert(s.id, placement) != Some(placement);
            for key in &s.removed {
                self.drop_key((Some(s.id), key.map(i64::from)));
            }
        }
        let entries: Vec<_> = deliveries(b)
            .zip(&b.versions)
            .map(|((k, m), &v)| (k, m, v))
            .collect();
        let direct = self.budget.is_unlimited()
            || (self.queue.is_empty() && {
                let mut total = 0usize;
                entries.len() <= self.budget.max_chunks
                    && entries.iter().all(|&(k, m, v)| {
                        let old = self.meshes.get(&k).map(|r| r.parts);
                        let in_place = Geometry::can_replace_in_place(old, m, v.geometry);
                        total = total.saturating_add(estimate_mesh_bytes(m, in_place));
                        total <= self.budget.max_bytes
                    })
            });
        if direct {
            self.apply_direct(entries);
        } else {
            self.queue.advance_tick();
            for (k, m, version) in entries {
                self.queue.enqueue(k, m.clone(), version);
            }
            self.drain_uploads(eye, false);
        }
        self.stamp = b.stamp;
        true
    }

    fn apply_direct(&mut self, entries: Vec<(Key, &ChunkMesh, MeshVersion)>) {
        let flags: Vec<_> = entries
            .iter()
            .map(|&(k, m, v)| {
                let old = self.meshes.get(&k).map(|r| r.parts);
                (m, !Geometry::can_replace_in_place(old, m, v.geometry))
            })
            .collect();
        let packed = {
            mw_telemetry::trace::zone!("upload.chunks.pack", flags.len());
            self.packer.pack_borrowed(&flags)
        };
        mw_telemetry::trace::zone!("upload.chunks.store", entries.len());
        for (((k, m, version), (_, need_idx)), data) in entries.into_iter().zip(flags).zip(packed) {
            let old = self.meshes.remove(&k).map(|r| r.parts);
            let parts = self.geometry.update_packed(old, data, !need_idx);
            self.meshes.insert(
                k,
                Resident {
                    version,
                    parts,
                    lamps: m.lamps.clone(),
                },
            );
            self.dirty = true;
        }
    }

    pub fn drain_uploads(&mut self, eye: DVec3, unlimited: bool) -> usize {
        let taken = self
            .queue
            .take_batch(eye, &self.spaces, &self.meshes, self.budget, unlimited);
        if taken.is_empty() {
            return 0;
        }
        let mut meta = Vec::with_capacity(taken.len());
        let mut work = Vec::with_capacity(taken.len());
        for q in taken {
            let old = self.meshes.get(&q.key).map(|r| r.parts);
            let in_place = Geometry::can_replace_in_place(old, &q.mesh, q.version.geometry);
            meta.push((q.key, q.version, in_place));
            work.push((q.mesh, !in_place));
        }
        let packed = {
            mw_telemetry::trace::zone!("upload.chunks.pack", work.len());
            self.packer.pack_owned(work)
        };
        let count = packed.len();
        mw_telemetry::trace::zone!("upload.chunks.store", count);
        for ((key, version, in_place), (mesh, data)) in meta.into_iter().zip(packed) {
            let old = self.meshes.remove(&key).map(|r| r.parts);
            let parts = self.geometry.update_packed(old, data, in_place);
            self.meshes.insert(
                key,
                Resident {
                    version,
                    parts,
                    lamps: mesh.lamps,
                },
            );
            self.dirty = true;
        }
        count
    }

    pub fn has_pending_uploads(&self) -> bool {
        !self.queue.is_empty()
    }

    #[cfg(test)]
    pub fn pending_uploads(&self) -> usize {
        self.queue.len()
    }

    pub fn resident(&self) -> usize {
        self.meshes.keys().filter(|k| k.0.is_none()).count()
    }
}
