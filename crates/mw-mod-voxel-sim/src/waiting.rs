//! 等待检查的格子。模拟范围外的按区块收在一边，不参加每步的弹出和插回。
//!
//! 载入的地形越多，范围外排着的格子越多，每步整理一遍就越慢。收起来以后，每步只多花
//! “看哪些区块重新进了范围”的功夫。对外仍是一个集合：个数、内容、存档字节和谁先处理
//! 都与不分开放时一样。

use crate::cells::Pos;
use crate::fall::{pos_of, Key};
use mw_world::{coord, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 待查格集合。一格只在其中一处。
#[derive(Clone, Debug, Default)]
pub(crate) struct Waiting {
    /// 可能要处理的，按队列键排。
    live: BTreeSet<Key>,
    /// 上次轮到时在模拟范围外的，按区块放。没有空的区块。
    parked: BTreeMap<Pos, BTreeSet<Key>>,
}

fn chunk_of(k: Key) -> Pos {
    pos_of(k).map(|c| c.div_euclid(coord(CHUNK_SIZE)))
}

impl Waiting {
    pub(crate) fn insert(&mut self, k: Key) {
        if !self.is_parked(k) {
            self.live.insert(k);
        }
    }

    fn is_parked(&self, k: Key) -> bool {
        !self.parked.is_empty()
            && self
                .parked
                .get(&chunk_of(k))
                .is_some_and(|s| s.contains(&k))
    }

    pub(crate) fn len(&self) -> usize {
        self.live.len() + self.parked.values().map(BTreeSet::len).sum::<usize>()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.live.is_empty() && self.parked.is_empty()
    }

    /// 全部待查格，按队列键升序。
    pub(crate) fn sorted(&self) -> Vec<Key> {
        let mut all: Vec<Key> = self.live.iter().copied().collect();
        all.extend(self.parked.values().flatten());
        // 每个区块里本来有序，稳定排序会直接合并这些有序段。
        all.sort();
        all
    }

    /// 丢掉这些区块里的。
    ///
    /// 走远时每拍都要丢一批区块，而排着的格子可能很多：格子多过按区块查的次数时，
    /// 只查这几块占的区间，不把整个队列过一遍。
    pub(crate) fn forget(&mut self, chunks: &BTreeSet<Pos>) {
        for chunk in chunks {
            self.parked.remove(chunk);
        }
        let ranges = chunks.len() * (CHUNK_SIZE * CHUNK_SIZE) as usize;
        if self.live.len() <= ranges {
            self.live.retain(|&k| !chunks.contains(&chunk_of(k)));
            return;
        }
        let mut gone = Vec::new();
        for chunk in chunks {
            let [x, y, z] = chunk.map(|c| c * coord(CHUNK_SIZE));
            let last = coord(CHUNK_SIZE - 1);
            for dy in 0..=last {
                for dx in 0..=last {
                    let row = (y + dy, x + dx, z)..=(y + dy, x + dx, z + last);
                    gone.extend(self.live.range(row).copied());
                }
            }
        }
        for k in gone {
            self.live.remove(&k);
        }
    }

    /// 每步开头：把重新进了范围的区块放回来。`None` 表示不分范围。
    pub(crate) fn wake(&mut self, active: Option<&BTreeSet<Pos>>) {
        if self.parked.is_empty() {
            return;
        }
        let Some(active) = active else {
            self.live
                .extend(std::mem::take(&mut self.parked).into_values().flatten());
            return;
        };
        let back: Vec<Pos> = if active.len() < self.parked.len() {
            let held = active.iter().filter(|c| self.parked.contains_key(*c));
            held.copied().collect()
        } else {
            let near = self.parked.keys().filter(|c| active.contains(*c));
            near.copied().collect()
        };
        for chunk in back {
            self.live
                .extend(self.parked.remove(&chunk).into_iter().flatten());
        }
    }

    /// 取出范围内最靠前（`reverse` 时最靠后）的一格，路上碰到范围外的收到一边。
    pub(crate) fn pop(&mut self, active: Option<&BTreeSet<Pos>>, reverse: bool) -> Option<Key> {
        loop {
            let k = if reverse {
                self.live.pop_last()
            } else {
                self.live.pop_first()
            }?;
            let chunk = chunk_of(k);
            if active.is_none_or(|set| set.contains(&chunk)) {
                return Some(k);
            }
            self.parked.entry(chunk).or_default().insert(k);
        }
    }
}

impl Extend<Key> for Waiting {
    fn extend<T: IntoIterator<Item = Key>>(&mut self, keys: T) {
        for k in keys {
            self.insert(k);
        }
    }
}

impl FromIterator<Key> for Waiting {
    fn from_iter<T: IntoIterator<Item = Key>>(keys: T) -> Self {
        Self {
            live: keys.into_iter().collect(),
            parked: BTreeMap::new(),
        }
    }
}

/// 只比内容，不比收在哪一边。
impl PartialEq for Waiting {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.sorted() == other.sorted()
    }
}

impl Eq for Waiting {}

#[cfg(test)]
mod tests {
    use super::*;

    /// 队列键是 `(y, x, z)`。
    const NEAR: [Key; 2] = [(1, 2, 3), (5, 2, 3)];
    const FAR: [Key; 2] = [(0, 40, 0), (3, 41, 0)];

    fn all() -> Waiting {
        NEAR.into_iter().chain(FAR).collect()
    }

    #[test]
    fn far_cells_step_aside_once_and_come_back_in_order() {
        let here = BTreeSet::from([[0, 0, 0]]);
        let mut w = all();
        assert_eq!(w.pop(Some(&here), false), Some(NEAR[0]));
        assert_eq!(w.pop(Some(&here), false), Some(NEAR[1]));
        assert_eq!(w.pop(Some(&here), false), None);
        assert_eq!((w.live.len(), w.len()), (0, 2));
        assert_eq!(w.sorted(), FAR);
        // 收着的再报一次不会变成两份。
        w.insert(FAR[0]);
        assert_eq!(w.len(), 2);
        // 别处进了范围不影响它，自己进了才回来。
        w.wake(Some(&here));
        assert_eq!(w.live.len(), 0);
        let there = BTreeSet::from([[2, 0, 0]]);
        w.wake(Some(&there));
        assert!(w.parked.is_empty());
        assert_eq!(w.pop(Some(&there), true), Some(FAR[1]));
        assert_eq!(w.pop(None, false), Some(FAR[0]));
        assert!(w.is_empty());
    }

    #[test]
    fn where_a_cell_is_kept_does_not_show_from_outside() {
        let mut w = all();
        let first = w.pop(Some(&BTreeSet::new()), false);
        assert_eq!(first, None);
        assert_eq!(w.parked.len(), 2);
        assert_eq!(w, all());
        w.forget(&BTreeSet::from([[2, 0, 0]]));
        assert_eq!(w.sorted(), NEAR);
        w.wake(None);
        w.forget(&BTreeSet::from([[0, 0, 0]]));
        assert!(w.is_empty());
    }

    #[test]
    fn forgetting_by_range_drops_exactly_the_cells_of_those_chunks() {
        // 队列比按区块查的次数长，走区间那条路。
        let cells = (-20..20).flat_map(|x| (-20..20).map(move |z| (x * 3, x, z)));
        let chunks = BTreeSet::from([[0, 0, 0], [-1, -1, -1]]);
        let mut ranged: Waiting = cells.collect();
        assert!(ranged.live.len() > chunks.len() * 256);
        let kept: Vec<Key> = ranged
            .sorted()
            .into_iter()
            .filter(|&k| !chunks.contains(&chunk_of(k)))
            .collect();
        assert!(kept.len() < ranged.len());
        ranged.forget(&chunks);
        assert_eq!(ranged.sorted(), kept);
    }
}
