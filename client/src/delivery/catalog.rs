//! 最新资源清单。生产端在同步借用结束后接管增量，不复制顶点或索引。
use super::{Batch, Changes, MeshVersion, SpaceFrame, Stamp};
use crate::voxel::{ChunkMesh, MeshPart, PlacedHull, SpaceId};
use std::collections::{BTreeMap, BTreeSet};

type Key = [i64; 3];
type Meshes = BTreeMap<Key, (u64, ChunkMesh)>;

/// 来自回放或跨线程消费者的同步结果。Gap 需要重新请求 snapshot。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reject {
    Stale,
    Gap,
    Invalid,
}

#[derive(Default)]
pub struct Catalog {
    stamp: Stamp,
    terrain: Meshes,
    spaces: BTreeMap<SpaceId, (SpaceFrame, Meshes)>,
    liquids: Vec<u16>,
    hulls: Vec<PlacedHull>,
}

fn same_shape(a: &MeshPart, b: &MeshPart) -> bool {
    a.indices == b.indices
        && a.vertices.len() == b.vertices.len()
        && a.vertices
            .iter()
            .zip(&b.vertices)
            .all(|(a, b)| a.pos == b.pos)
}

fn version(
    space: Option<SpaceId>,
    m: &ChunkMesh,
    old: Option<&(u64, ChunkMesh)>,
    seq: u64,
) -> MeshVersion {
    MeshVersion {
        space,
        key: m.key,
        revision: m.revision,
        load: old.map_or(seq, |e| e.0),
        geometry: old.is_none_or(|(_, p)| {
            !same_shape(&p.opaque, &m.opaque) || !same_shape(&p.translucent, &m.translucent)
        }),
        lamps: old.is_none_or(|(_, p)| p.lamps != m.lamps),
    }
}

fn prepare(
    meshes: &mut Vec<ChunkMesh>,
    space: Option<SpaceId>,
    old: Option<&Meshes>,
    removed: &[Key],
    seq: u64,
    versions: &mut Vec<MeshVersion>,
) {
    let gone: BTreeSet<_> = removed.iter().copied().collect();
    // 合并同批多次交付，只用最后一个最高修订，保留原始绘制次序。
    let mut newest = BTreeMap::new();
    for (i, m) in meshes.iter().enumerate() {
        let item = newest.entry(m.key).or_insert((m.revision, i));
        *item = (*item).max((m.revision, i));
    }
    let mut indices = 0..;
    meshes.retain(|m| {
        if newest[&m.key].1 != indices.next().unwrap() {
            return false;
        }
        let last = old
            .and_then(|map| map.get(&m.key))
            .filter(|_| !gone.contains(&m.key));
        if last.is_some_and(|(_, p)| p.revision >= m.revision) {
            return false;
        }
        versions.push(version(space, m, last, seq));
        true
    });
}

impl Catalog {
    pub fn stamp(&self) -> Stamp {
        self.stamp
    }
    pub fn mesh(&self, space: Option<SpaceId>, key: Key) -> Option<(u64, &ChunkMesh)> {
        let table = match space {
            Some(id) => &self.spaces.get(&id)?.1,
            None => &self.terrain,
        };
        table.get(&key).map(|(load, m)| (*load, m))
    }

    /// 只接收已通过游戏流式加载器校验的结果。世界代次由游戏入口分配，从 1 开始。
    pub fn publish<T>(
        &mut self,
        world: u64,
        mut changes: Changes,
        consume: impl FnOnce(&Batch) -> T,
    ) -> T {
        assert!(world > 0 && world >= self.stamp.world);
        let full = world != self.stamp.world;
        let sequence = if full { 1 } else { self.stamp.sequence + 1 };
        let mut versions = Vec::new();
        prepare(
            &mut changes.meshes,
            None,
            (!full).then_some(&self.terrain),
            &changes.removed,
            sequence,
            &mut versions,
        );
        for s in &mut changes.spaces.frames {
            let old = self
                .spaces
                .get(&s.id)
                .filter(|_| !full && !changes.spaces.gone.contains(&s.id));
            let removed: Vec<_> = s.removed.iter().map(|k| k.map(i64::from)).collect();
            prepare(
                &mut s.meshes,
                Some(s.id),
                old.map(|p| &p.1),
                &removed,
                sequence,
                &mut versions,
            );
        }
        if !full && changes.liquids.as_ref() == Some(&self.liquids) {
            changes.liquids = None;
        }
        let batch = Batch {
            stamp: Stamp { world, sequence },
            full,
            changes,
            versions,
        };
        let result = consume(&batch);
        self.commit(batch);
        result
    }

    /// 只在设备重建、序号缺口或新订阅者加入时复制一次。正常帧不会遍历常驻清单。
    pub fn snapshot(&self) -> Batch {
        let mut out = Batch {
            stamp: self.stamp,
            full: true,
            changes: Changes {
                liquids: Some(self.liquids.clone()),
                hulls: self.hulls.clone(),
                ..Default::default()
            },
            versions: Vec::new(),
        };
        let mut emit = |space, table: &Meshes| {
            table
                .values()
                .map(|(load, m)| {
                    out.versions.push(version(space, m, None, *load));
                    m.clone()
                })
                .collect()
        };
        out.changes.meshes = emit(None, &self.terrain);
        for (id, (pose, meshes)) in &self.spaces {
            out.changes.spaces.frames.push(SpaceFrame {
                meshes: emit(Some(*id), meshes),
                cut: true,
                ..pose.clone()
            });
        }
        out
    }

    /// 用于外部消费者。拒绝整批后保持原清单，不能部分提交。
    pub fn accept(&mut self, batch: Batch) -> Result<(), Reject> {
        self.receive(batch, |_| {})
    }

    pub(super) fn receive(
        &mut self,
        batch: Batch,
        consume: impl FnOnce(&Batch),
    ) -> Result<(), Reject> {
        let stamp = batch.stamp;
        if stamp.world == 0 || stamp.sequence == 0 {
            return Err(Reject::Invalid);
        }
        if stamp < self.stamp || (!batch.full && stamp == self.stamp) {
            return Err(Reject::Stale);
        }
        if !batch.full
            && (self.stamp.world != stamp.world
                || self.stamp.sequence.checked_add(1) != Some(stamp.sequence))
        {
            return Err(Reject::Gap);
        }
        let c = &batch.changes;
        let mut tags = batch.versions.iter();
        let mut check = |space, meshes: &[ChunkMesh], removed: &[Key]| {
            let mut seen = BTreeSet::new();
            let gone: BTreeSet<_> = removed.iter().copied().collect();
            for m in meshes {
                let tag = tags.next().ok_or(Reject::Invalid)?;
                if !seen.insert(m.key)
                    || tag.load == 0
                    || tag.load > stamp.sequence
                    || !m.opaque.is_valid()
                    || !m.translucent.is_valid()
                {
                    return Err(Reject::Invalid);
                }
                let old = if batch.full || gone.contains(&m.key) {
                    None
                } else {
                    match space {
                        None => self.terrain.get(&m.key),
                        Some(id) => self
                            .spaces
                            .get(&id)
                            .filter(|_| !c.spaces.gone.contains(&id))
                            .and_then(|p| p.1.get(&m.key)),
                    }
                };
                if old.is_some_and(|(load, p)| tag.load != *load || m.revision <= p.revision) {
                    return Err(Reject::Stale);
                }
                let seq = if batch.full { tag.load } else { stamp.sequence };
                if *tag != version(space, m, old, seq) {
                    return Err(Reject::Invalid);
                }
            }
            Ok(())
        };
        check(None, &c.meshes, &c.removed)?;
        let mut ids = BTreeSet::new();
        for s in &c.spaces.frames {
            if !ids.insert(s.id)
                || s.meshes
                    .iter()
                    .any(|m| m.key.iter().any(|&i| i32::try_from(i).is_err()))
            {
                return Err(Reject::Invalid);
            }
            let removed: Vec<_> = s.removed.iter().map(|k| k.map(i64::from)).collect();
            check(Some(s.id), &s.meshes, &removed)?;
        }
        if tags.next().is_some() {
            return Err(Reject::Invalid);
        }
        consume(&batch);
        self.commit(batch);
        Ok(())
    }

    fn commit(&mut self, batch: Batch) {
        if batch.full {
            *self = Self::default();
        }
        self.stamp = batch.stamp;
        let c = batch.changes;
        if let Some(v) = c.liquids {
            self.liquids = v;
        }
        self.hulls = c.hulls;
        let mut tags = batch.versions.into_iter();
        let mut insert = |map: &mut Meshes, m: ChunkMesh| {
            map.insert(m.key, (tags.next().unwrap().load, m));
        };
        for k in c.removed {
            self.terrain.remove(&k);
        }
        for m in c.meshes {
            insert(&mut self.terrain, m);
        }
        for id in c.spaces.gone {
            self.spaces.remove(&id);
        }
        for mut s in c.spaces.frames {
            let chunks = std::mem::take(&mut s.meshes);
            let removed = std::mem::take(&mut s.removed);
            let (_, map) = self
                .spaces
                .entry(s.id)
                .and_modify(|e| e.0 = s.clone())
                .or_insert_with(|| (s, Meshes::new()));
            for k in removed {
                map.remove(&k.map(i64::from));
            }
            for m in chunks {
                insert(map, m);
            }
        }
    }
}
