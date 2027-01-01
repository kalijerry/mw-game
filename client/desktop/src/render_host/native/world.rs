//! 游戏已按版本合并每批增量。这里只保留地址、姿态、灯和提交凭据，不再复制完整世界。
use super::geometry::{Geometry, Shape};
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

#[derive(Default)]
pub(super) struct World {
    pub stamp: Stamp,
    pub meshes: BTreeMap<Key, Resident>,
    pub spaces: BTreeMap<SpaceId, Option<Placement>>,
    pub geometry: Geometry,
    pub dirty: bool,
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
                .meshes
                .get(&k)
                .filter(|_| self.stamp.world == b.stamp.world);
            if b.full {
                if old.is_some_and(|r| (v.load, v.revision) < (r.version.load, r.version.revision))
                {
                    return false;
                }
            } else if let Some(old) = old.filter(|_| !removed) {
                if v.load != old.version.load || v.revision <= old.version.revision {
                    return false;
                }
            } else if v.load != b.stamp.sequence || !v.geometry {
                return false;
            }
        }
        versions.next().is_none()
    }

    fn drop_key(&mut self, k: Key) {
        if let Some(m) = self.meshes.remove(&k) {
            for s in m.parts {
                self.geometry.release(s);
            }
            self.dirty = true;
        }
    }

    pub fn apply(&mut self, b: &Batch) -> bool {
        if !self.accepts(b) {
            return false;
        }
        if b.full {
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
        for ((k, m), &version) in deliveries(b).zip(&b.versions) {
            let old = self.meshes.remove(&k);
            let parts = self
                .geometry
                .update(m, old.map(|p| p.parts), version.geometry);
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
        self.stamp = b.stamp;
        true
    }
    pub fn resident(&self) -> usize {
        self.meshes.keys().filter(|k| k.0.is_none()).count()
    }
}
