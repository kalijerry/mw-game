//! 装卸按两份快照之间的净变化通知，碰撞场看最终内容，机器和设施另看修订。

use super::*;
use mw_world::{BlockId, LocalPos};
use std::collections::BTreeSet;

const A: ChunkPos = ChunkPos::new(-5, 1, 0);
const B: ChunkPos = ChunkPos::new(0, 0, 0);
const C: ChunkPos = ChunkPos::new(1, -1, 0);

/// 分别模拟新装载通知、按修订重扫的工厂镜像和掉落物碰撞场，对照旧的全表算法。
#[derive(Default)]
struct Observers {
    previous: BTreeSet<ChunkPos>,
    seen: BTreeMap<ChunkPos, u64>,
    field: BTreeMap<ChunkPos, Chunk>,
    mounts: Option<u64>,
    machine: Option<u64>,
    drops: Option<u64>,
}

impl Observers {
    fn compare(&mut self, snap: &TerrainSnapshot, revs: &BTreeMap<[Coord; 3], u64>) {
        let (gone, fresh) =
            snap.residency_changes(&mut self.mounts, self.previous.iter().copied(), |c| {
                self.previous.contains(&c)
            });
        let now: BTreeSet<_> = snap.chunks.keys().copied().collect();
        assert!(gone.iter().eq(self.previous.difference(&now)));
        assert!(fresh.iter().eq(now.difference(&self.previous)));
        self.previous = now;

        let stale = snap.stale_chunks(&mut self.machine, &self.seen, revs);
        let expected: Vec<_> = snap
            .chunks
            .iter()
            .filter_map(|(&c, chunk)| {
                let rev = revs.get(&[c.x, c.y, c.z]).copied().unwrap_or(0);
                (self.seen.get(&c) != Some(&rev)).then_some((c, chunk, rev))
            })
            .collect();
        assert_eq!(stale, expected);
        self.seen.extend(stale.into_iter().map(|(c, _, r)| (c, r)));

        snap.sync_chunks(&mut self.drops, &mut self.field);
        assert_eq!(self.field, snap.chunks);
    }
}

#[test]
fn unloading_and_reloading_between_observations_matches_full_scan() {
    use TerrainEvent::{Dropped, Edited, Mounted};
    let mut obs = Observers::default();
    let mut snap = TerrainSnapshot::default();
    let mut revs = BTreeMap::new();
    snap.chunks.insert(B, Chunk::default());
    obs.compare(&snap, &revs);
    // 同一拍 B 先卸后装，C 和 A 逆序抵达，A 还反复装卸了一次。
    snap.chunks.insert(A, Chunk::default());
    snap.chunks.insert(C, Chunk::default());
    snap.log.append(&mut vec![
        Dropped(B),
        Mounted(C),
        Mounted(A),
        Dropped(A),
        Mounted(B),
        Mounted(A),
    ]);
    obs.compare(&snap, &revs);
    // 装回不同内容，驻留集不变，碰撞场和按修订重扫的宿主都要看到差异。
    snap.chunks.insert(B, Chunk::filled(BlockId(1)));
    revs.insert([0; 3], 1);
    snap.log.append(&mut vec![Dropped(B), Mounted(B)]);
    obs.compare(&snap, &revs);
    // 隔拍卸掉再装回，物理和畜牧需要再次收到通知，镜像则保留修订。
    snap.chunks.remove(&B);
    snap.log.append(&mut vec![Dropped(B)]);
    obs.compare(&snap, &revs);
    snap.chunks.insert(B, Chunk::filled(BlockId(1)));
    snap.log.append(&mut vec![Mounted(B)]);
    obs.compare(&snap, &revs);
    // 同一块改多次，另一个区块只变修订。
    for (old, new) in [(1, 2), (2, 3)] {
        snap.chunks
            .get_mut(&B)
            .unwrap()
            .set(LocalPos::new(0, 0, 0), BlockId(new));
        snap.log.append(&mut vec![Edited {
            at: B.origin(),
            old: BlockId(old),
            new: BlockId(new),
        }]);
    }
    revs.insert([0; 3], 3);
    revs.insert([A.x, A.y, A.z], 1);
    obs.compare(&snap, &revs);
    obs.compare(&snap, &revs);
}

#[test]
fn incomplete_or_missing_history_falls_back_to_snapshot() {
    use TerrainEvent::{Dropped, Mounted};
    let mut obs = Observers::default();
    let mut snap = TerrainSnapshot::default();
    let revs = BTreeMap::new();
    obs.compare(&snap, &revs);
    // 无流水的整份快照也要发现后来到达的天然区块。
    snap.chunks.insert(A, Chunk::default());
    obs.compare(&snap, &revs);
    // 落后超过流水保留长度，最早的装卸已经看不见。
    snap.chunks.remove(&A);
    snap.chunks.insert(C, Chunk::default());
    snap.log.append(&mut vec![Dropped(A), Mounted(C)]);
    snap.log.append(&mut vec![Dropped(B); 65_536]);
    assert!(snap.log.since(0).is_none());
    obs.compare(&snap, &revs);
    // 补齐后再次走增量。
    snap.chunks.insert(B, Chunk::default());
    snap.log.append(&mut vec![Mounted(B)]);
    obs.compare(&snap, &revs);
}
