//! 在途光照会挡住附近的网格任务。将 4×4×4 个位置的覆盖计数存在一起，
//! 每次增减 5×5×5 的范围只需定位八个小表。

use mw_coord::Coord;
use mw_world::ChunkPos;
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::ops::Range;

#[derive(Default)]
struct Tile {
    /// 与小表相交的在途任务数。重叠部分只解除返回的那一份。
    jobs: usize,
    counts: [[[u32; 4]; 4]; 4],
}

#[derive(Default)]
pub(super) struct LightBusy {
    tiles: HashMap<ChunkPos, Tile>,
}

/// 长度 5 的闭区间总是横跨两个长度 4 的小表。负坐标也按向下取整划分。
fn split(center: Coord) -> [(Coord, Range<usize>); 2] {
    let start = center - 2;
    let key = start.div_euclid(4);
    let first = start.rem_euclid(4) as usize;
    [(key, first..4), (key + 1, 0..first + 1)]
}

impl LightBusy {
    pub(super) fn contains(&self, p: ChunkPos) -> bool {
        let [x, y, z] = [p.x, p.y, p.z];
        let key = ChunkPos::new(x.div_euclid(4), y.div_euclid(4), z.div_euclid(4));
        let Some(tile) = self.tiles.get(&key) else {
            return false;
        };
        let [x, y, z] = [x, y, z].map(|c| c.rem_euclid(4) as usize);
        tile.counts[y][z][x] != 0
    }

    /// 每次派发和收回各调一次。撤销后旧结果仍会返回，同一中心也可能同时有新任务。
    pub(super) fn update(&mut self, p: ChunkPos, up: bool) {
        for (y, ys) in split(p.y) {
            for (z, zs) in split(p.z) {
                for (x, xs) in split(p.x) {
                    let key = ChunkPos::new(x, y, z);
                    let mut entry = match self.tiles.entry(key) {
                        Entry::Occupied(entry) => entry,
                        Entry::Vacant(entry) => {
                            debug_assert!(up);
                            entry.insert_entry(Tile::default())
                        }
                    };
                    let tile = entry.get_mut();
                    if up {
                        tile.jobs += 1;
                    } else if tile.jobs == 1 {
                        entry.remove();
                        continue;
                    } else {
                        tile.jobs -= 1;
                    }
                    for plane in &mut tile.counts[ys.clone()] {
                        for row in &mut plane[zs.clone()] {
                            for count in &mut row[xs.clone()] {
                                if up {
                                    *count += 1;
                                } else {
                                    *count -= 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(busy: &LightBusy, origin: ChunkPos, jobs: &[ChunkPos]) {
        for y in -6..=6 {
            for z in -6..=6 {
                for x in -6..=6 {
                    let p = origin.offset([x, y, z]);
                    let expected = jobs.iter().any(|q| {
                        p.x.abs_diff(q.x) <= 2 && p.y.abs_diff(q.y) <= 2 && p.z.abs_diff(q.z) <= 2
                    });
                    assert_eq!(busy.contains(p), expected, "{p:?} {jobs:?}");
                }
            }
        }
    }

    #[test]
    fn all_alignments_cover_exactly_five_chunks_per_axis() {
        let mut busy = LightBusy::default();
        for y in -2..2 {
            for z in -2..2 {
                for x in -2..2 {
                    let p = ChunkPos::new(x, y, z);
                    busy.update(p, true);
                    assert_eq!(busy.tiles.len(), 8);
                    check(&busy, p, &[p]);
                    busy.update(p, false);
                    assert!(busy.tiles.is_empty());
                }
            }
        }
    }

    #[test]
    fn late_and_overlapping_tasks_release_only_their_own_coverage() {
        let mut busy = LightBusy::default();
        let a = ChunkPos::new(-5_000_000_002, 1, 5_000_000_003);
        let b = a.offset([3, -3, 0]);
        let c = a.offset([0, 1, 4]);
        for p in [a, b, a, c] {
            busy.update(p, true);
        }
        check(&busy, a, &[a, b, c]);
        busy.update(b, false);
        busy.update(a, false);
        check(&busy, a, &[a, c]);
        busy.update(a, false);
        check(&busy, a, &[c]);
        busy.update(c, false);
        assert!(busy.tiles.is_empty());
    }
}
