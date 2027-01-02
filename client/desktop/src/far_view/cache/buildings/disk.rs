//! 建筑缓存只加速重建。区块和名称表始终来自存档当前代，标记单独保存。
use super::{limit, Column, Marks, Records, Source, LIMIT};
use mw_save::generation::{valid_slug, DirIo, FileRef, GenStore, Manifest, Pos3, MAIN_DIM};
use mw_save::{decode_chunk, WorldMeta};
use mw_world::{ChunkPos, Coord, IdRemap, WORLD_LIMIT};
use std::collections::BTreeMap;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

mod codec;
mod slots;
#[cfg(test)]
mod tests;

use slots::Kind;

// 区域由八个区块组成一边。整条文件链超出上限就略过，不把异常存档读进内存。
const EDGE: Coord = 8;
const MAX_CHAIN: u64 = 32 * 1024 * 1024;
type Index = BTreeMap<Pos3, (u64, Records)>;

pub(super) struct Disk {
    root: PathBuf,
    dim: String,
    owner: u64,
    key: u64,
}

fn hash(value: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

fn valid(p: ChunkPos) -> bool {
    [p.x, p.y, p.z]
        .into_iter()
        .all(|v| v.unsigned_abs() <= (WORLD_LIMIT / 16) as u64)
}

fn region(p: ChunkPos) -> Pos3 {
    [p.x, p.y, p.z].map(|v| v.div_euclid(EDGE))
}

// 在区域边界处，标记还会改变相邻区域的收录阈值，不能只看本区域。
fn affected(marks: &Marks) -> BTreeMap<Pos3, u64> {
    let mut out = BTreeMap::new();
    for &p in marks {
        let [x, y, z] = region(p);
        let span = |c: Coord, r| {
            let from = if c.rem_euclid(EDGE) == 0 { r - 1 } else { r };
            let to = if c.rem_euclid(EDGE) == EDGE - 1 {
                r + 1
            } else {
                r
            };
            from..=to
        };
        for i in span(p.x, x) {
            for j in span(p.z, z) {
                let value = out.entry([i, y, j]).or_insert(0);
                *value = hash((*value, p));
            }
        }
    }
    out
}

impl Disk {
    pub(super) fn new(root: PathBuf, dim: String, key: u64) -> Option<Self> {
        if !valid_slug(&dim) {
            return None;
        }
        let root = root.canonicalize().ok()?;
        let owner = hash((&root, &dim));
        Some(Self {
            root,
            dim,
            owner,
            key,
        })
    }

    pub(super) fn save_marks(&self, marks: &Marks) {
        let _ = self.write(Kind::Marks, &codec::encode_marks(marks));
    }

    pub(super) fn restore(&self, source: &Source, focus: [Coord; 2]) -> (Marks, Records) {
        let marks = self
            .read(Kind::Marks)
            .and_then(|b| codec::marks(&b))
            .unwrap_or_default();
        let records = self.snapshot(source, focus, &marks).unwrap_or_default();
        (marks, records)
    }

    fn snapshot(&self, source: &Source, focus: [Coord; 2], marks: &Marks) -> Option<Records> {
        let store = GenStore::open(DirIo::open_readonly(&self.root).ok()?).ok()?;
        if store.fell_back() {
            return None;
        }
        let manifest = store.manifest()?;
        let bytes = store.read_meta().ok()??;
        let meta = WorldMeta::from_text(std::str::from_utf8(&bytes).ok()?).ok()?;
        let remap = meta.names.remap_to(source.registry.as_ref());
        let identity = hash((self.key, meta.seed, meta.names.names()));
        let changes = affected(marks);
        // 数万个区域的大存档也只保留有限候选。先排标记和邻区，再按距落脚点排序。
        let [x, z] = focus.map(|v| v.div_euclid(EDGE));
        let mut regions = std::collections::BinaryHeap::with_capacity(LIMIT + 1);
        let mut consider = |r: Pos3| {
            let rank = (
                !changes.contains_key(&r),
                r[0].abs_diff(x).max(r[2].abs_diff(z)),
                r,
            );
            if regions.len() < LIMIT {
                regions.push(rank);
            } else if let Some(mut last) = regions.peek_mut() {
                if rank < *last {
                    *last = rank;
                }
            }
        };
        if self.dim == MAIN_DIM {
            manifest.regions.keys().copied().for_each(consider);
        } else {
            for (dim, r) in manifest.dim_regions.keys() {
                if dim == &self.dim {
                    consider(*r);
                }
            }
        }
        let mut old = self
            .read(Kind::Index)
            .and_then(|b| codec::index(&b))
            .unwrap_or_default();
        let mut index = Index::new();
        let mut count = 0;
        let mut dirty = false;
        let mut tail = Records::new();
        for (_, _, r) in regions.into_sorted_vec() {
            if count == LIMIT {
                break;
            }
            let Some(stamp) = self.stamp(manifest, r, identity, changes.get(&r).copied()) else {
                continue;
            };
            let data = match old.remove(&r) {
                Some((cached, data)) if cached == stamp => data,
                _ => {
                    dirty = true;
                    let Some(data) = self.rebuild(&store, r, source, &remap, marks) else {
                        continue;
                    };
                    // 写盘线程可能刚完成一代并清理旧文件。不能给已改变的数据签上旧摘要。
                    if self.stamp(manifest, r, identity, changes.get(&r).copied()) != Some(stamp) {
                        continue;
                    }
                    data
                }
            };
            count += data.len();
            if count > LIMIT {
                // 不能把不完整的区域写成下次可复用的完整区域。
                tail = data;
                break;
            }
            index.insert(r, (stamp, data));
        }
        if dirty || !old.is_empty() {
            let _ = self.write(Kind::Index, &codec::encode_index(&index));
        }
        for (_, data) in index.into_values() {
            tail.extend(data);
        }
        limit(&mut tail, focus);
        Some(tail)
    }

    fn stamp(&self, m: &Manifest, r: Pos3, key: u64, marks: Option<u64>) -> Option<u64> {
        let (base, deltas) = if self.dim == MAIN_DIM {
            (m.regions.get(&r)?, m.region_deltas.get(&r))
        } else {
            let id = (self.dim.clone(), r);
            (m.dim_regions.get(&id)?, m.dim_region_deltas.get(&id))
        };
        let mut total = 0_u64;
        let mut state = hash((key, r, marks));
        let files = std::iter::once(base).chain(deltas.into_iter().flatten());
        for FileRef { name, len, sum, .. } in files {
            total = total.checked_add(*len)?;
            if total > MAX_CHAIN {
                return None;
            }
            let info = fs::symlink_metadata(self.root.join(name)).ok()?;
            if !info.is_file() || info.len() != *len {
                return None;
            }
            state = hash((state, name, len, sum, info.modified().ok()?));
        }
        Some(state)
    }

    fn rebuild(
        &self,
        store: &GenStore<DirIo>,
        r: Pos3,
        source: &Source,
        remap: &IdRemap,
        marks: &Marks,
    ) -> Option<Records> {
        let chunks = store.read_region_entries_in(&self.dim, r).ok()??;
        if chunks.len() > 512 {
            return None;
        }
        let mut data = Records::new();
        for (p, bytes) in chunks {
            if !valid(p) || region(p) != r {
                return None;
            }
            let chunk = decode_chunk(&bytes, remap).ok()?;
            source.scan(p, &chunk, marks, &mut data);
        }
        Some(data)
    }
}
