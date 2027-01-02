//! 建筑差分只比较确认过或已有存档的区块，热区防抖，冷区在区域版本变化时扫描。
use super::super::{BlockColors, FarTerrain, VoxelGame};
use mw_world::{BlockRegistry, Chunk, ChunkPos, Coord, LocalPos, Registry};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{
    mpsc::{self, Receiver, SyncSender, TrySendError},
    Arc,
};
use std::time::{Duration, Instant};

mod disk;
mod summary;
pub(in crate::far_view) use summary::Snapshot;
type Batch = BTreeMap<ChunkPos, (Chunk, bool)>;
type Marks = BTreeSet<ChunkPos>;
type Records = BTreeMap<ChunkPos, Vec<Column>>;
const LIMIT: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Column {
    at: u8,
    y: u8,
    color: [u8; 3],
}

struct Source {
    terrain: Arc<FarTerrain>,
    colors: Arc<BlockColors>,
    registry: Arc<Registry>,
}

fn sensitive(marks: &Marks, p: ChunkPos) -> bool {
    (-1..=1).any(|x| {
        (-1..=1).any(|z| {
            marks.contains(&ChunkPos {
                x: p.x + x,
                y: p.y,
                z: p.z + z,
            })
        })
    })
}

fn limit<T>(items: &mut BTreeMap<ChunkPos, T>, focus: [Coord; 2]) {
    if items.len() <= LIMIT {
        return;
    }
    let mut keys: Vec<_> = items.keys().copied().collect();
    keys.sort_by_key(|p| p.x.abs_diff(focus[0]).max(p.z.abs_diff(focus[1])));
    for key in &keys[LIMIT..] {
        items.remove(key);
    }
}

fn diff(
    actual: &Chunk,
    base: &Chunk,
    registry: &Registry,
    color: impl Fn(&str) -> [u8; 3],
    marked: bool,
) -> Vec<Column> {
    let mut result = Vec::new();
    for at in 0..=255_u8 {
        for y in (0..16).rev() {
            let pos = LocalPos {
                x: at % 16,
                z: at / 16,
                y,
            };
            let id = actual.get(pos);
            if id == base.get(pos)
                || !registry.is_solid(id)
                || !registry.is_visible(id)
                || registry.is_liquid(id)
            {
                continue;
            }
            if let Some(def) = registry.def(id) {
                result.push(Column {
                    at,
                    y,
                    color: color(&def.name),
                });
            }
            break;
        }
    }
    if !marked && result.len() < 3 {
        result.clear();
    }
    result
}

impl Source {
    fn scan(&self, p: ChunkPos, c: &Chunk, marks: &Marks, records: &mut Records) {
        let base = self.terrain.baseline(p, &self.registry);
        let columns = diff(
            c,
            &base,
            &self.registry,
            |s| self.colors.of(s),
            sensitive(marks, p),
        );
        if columns.is_empty() {
            records.remove(&p);
        } else {
            records.insert(p, columns);
        }
    }
}

enum Message {
    Edit(Batch),
    Flush,
}
pub(in crate::far_view) struct Buildings {
    sender: SyncSender<Message>,
    ready: Receiver<Arc<Snapshot>>,
    pending: Batch,
    tracked: Marks,
    deadline: Option<Instant>,
}

impl Buildings {
    pub(in crate::far_view) fn start(
        game: &VoxelGame,
        terrain: Arc<FarTerrain>,
        colors: Arc<BlockColors>,
        key: u64,
    ) -> Option<Self> {
        let disk = disk::Disk::new(
            game.horizon_root()?.to_owned(),
            game.active_dimension_slug(),
            key,
        )?;
        let source = Source {
            terrain,
            colors,
            registry: game.registry_arc(),
        };
        let (sender, requests) = mpsc::sync_channel(4);
        let (reply, ready) = mpsc::sync_channel(2);
        let focus = super::super::here(game).map(|x| x.div_euclid(16));
        std::thread::Builder::new()
            .name("horizon-buildings".into())
            .spawn(move || {
                let (mut marks, mut records) = disk.restore(&source, focus);
                let publish = |data: &Records| {
                    reply
                        .send(Arc::new(Snapshot::new(data, source.terrain.sea())))
                        .is_ok()
                };
                // 即使读盘时已离开此世界，也要排空队列并写完已确认的标记。
                let mut listening = records.is_empty() || publish(&records);
                let mut dirty = Batch::new();
                while let Ok(msg) = requests.recv() {
                    match msg {
                        Message::Edit(batch) => {
                            for (&p, (_, edited)) in &batch {
                                if *edited {
                                    marks.insert(p);
                                }
                            }
                            while marks.len() > LIMIT {
                                marks.pop_first();
                            }
                            dirty.extend(batch);
                            limit(&mut dirty, focus);
                        }
                        Message::Flush => {
                            disk.save_marks(&marks);
                            if !listening {
                                dirty.clear();
                                continue;
                            }
                            for (p, (chunk, _)) in std::mem::take(&mut dirty) {
                                source.scan(p, &chunk, &marks, &mut records);
                            }
                            limit(&mut records, focus);
                            listening = publish(&records);
                        }
                    }
                }
                if !dirty.is_empty() {
                    disk.save_marks(&marks);
                }
            })
            .ok()?;
        Some(Self {
            sender,
            ready,
            pending: Batch::default(),
            tracked: Marks::default(),
            deadline: None,
        })
    }

    pub(in crate::far_view) fn poll(&mut self, game: &VoxelGame) -> Option<Arc<Snapshot>> {
        let now = Instant::now();
        let edits = game.take_horizon_changes();
        if !edits.is_empty() {
            self.tracked.extend(
                edits
                    .iter()
                    .filter_map(|(p, (_, edited))| edited.then_some(*p)),
            );
            self.pending.extend(edits);
            self.deadline = Some(now + Duration::from_secs(2));
        }
        if !self.pending.is_empty() {
            if let Err(TrySendError::Full(Message::Edit(batch))) = self
                .sender
                .try_send(Message::Edit(std::mem::take(&mut self.pending)))
            {
                self.pending = batch;
                limit(
                    &mut self.pending,
                    super::super::here(game).map(|v| v.div_euclid(16)),
                );
            }
        }
        if self.pending.is_empty()
            && self
                .deadline
                .is_some_and(|d| now >= d || self.tracked.iter().any(|p| !game.horizon_loaded(*p)))
            && self.sender.try_send(Message::Flush).is_ok()
        {
            self.deadline = None;
            self.tracked.clear();
        }
        self.ready.try_iter().last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_boundary_column_only_survives_in_the_marked_neighborhood() {
        let mut registry = Registry::new();
        let id = registry
            .register(mw_world::BlockDef::solid("base:tower", 1))
            .unwrap();
        let p = ChunkPos { x: -1, y: 8, z: 2 };
        let marks = Marks::from([p]);
        let mut chunk = Chunk::default();
        let empty = chunk.clone();
        let compare = |chunk: &Chunk, pos| {
            diff(
                chunk,
                &empty,
                &registry,
                |_| [11; 3],
                sensitive(&marks, pos),
            )
        };
        let far = ChunkPos { x: 1, ..p };
        for y in 0..16 {
            chunk.set(LocalPos::new(15, y, 0), id);
        }
        for dx in -1..=1 {
            for dz in -1..=1 {
                let at = ChunkPos {
                    x: p.x + dx,
                    z: p.z + dz,
                    ..p
                };
                assert_eq!(
                    compare(&chunk, at),
                    [Column {
                        at: 15,
                        y: 15,
                        color: [11; 3]
                    }]
                );
            }
        }
        assert!(compare(&chunk, far).is_empty());
        chunk.set(LocalPos::new(0, 0, 0), id);
        assert!(compare(&chunk, far).is_empty());
        chunk.set(LocalPos::new(0, 0, 1), id);
        assert_eq!(compare(&chunk, far).len(), 3);
    }
}
