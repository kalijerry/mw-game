//! 载具方块怎么分次交给客户端：有旧版的只给变过的格子，没有或落后太多的把整船分段给，
//! 船多大都发得完。
//!
//! 整船分段期间船照样会变。各段取的是当时的样子，客户端收全后算作第一段时的那一版，
//! 之后变过的格子下一次按变化补上，所以服务端不用为谁留一份快照。
use crate::seen::{BlockUpdate, VehicleBlocks};
use mw_space_store::Space;
use mw_world::{BlockId, BlockPos, Coord};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 一次回复里各辆加起来大约带多少段连续方块，每段线上 10 字节。
pub const REPLY_RUNS: usize = 6000;
/// 整船一段最多多少格。
pub const PAGE_CELLS: usize = 65_536;
/// 落后的格子不超过这么多就只发变化，再多整船重取。
pub const MOST_CHANGES: usize = 16_384;

/// 客户端手里有什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Have {
    /// 还没有。
    Nothing,
    /// 完整的某一版。
    At(u64),
    /// 整船取到一半。
    Partial {
        /// 第一段时的修订。
        base: u64,
        /// 已经收到的最后一格。
        after: [Coord; 3],
    },
}

/// 这次回复还装得下多少。
#[derive(Clone, Copy, Debug)]
pub struct Room {
    runs: usize,
    used: bool,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            runs: REPLY_RUNS,
            used: false,
        }
    }
}

/// 一辆载具的方块修订和改过哪些格子。
#[derive(Clone, Debug, Default)]
pub struct BlockLog {
    revision: u64,
    /// 从这一版起的改动记得全。
    floor: u64,
    /// 改过的格子，和最近一次改动时的修订。
    changed: BTreeMap<BlockPos, u64>,
    /// 排好序的整船，分段发时各段共用，一有改动就丢。
    sorted: Option<Arc<Vec<(BlockPos, BlockId)>>>,
}

impl BlockLog {
    /// 从 `revision` 起记。更早的版本只能整船重取。
    #[must_use]
    pub fn new(revision: u64) -> Self {
        Self {
            revision,
            floor: revision,
            ..Self::default()
        }
    }

    /// 现在的修订。
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 这些格子变了，修订换成 `revision`，须比原来的大。
    pub fn record(&mut self, revision: u64, cells: impl IntoIterator<Item = BlockPos>) {
        self.revision = revision;
        self.changed
            .extend(cells.into_iter().map(|at| (at, revision)));
        self.sorted = None;
    }

    /// 给手里是 `have` 的客户端带什么。已经是最新、或这次装不下时为 `None`。
    ///
    /// `name` 把方块换成名字。
    pub fn update(
        &mut self,
        space: &Space,
        have: Have,
        room: &mut Room,
        name: &dyn Fn(BlockId) -> String,
    ) -> Option<BlockUpdate> {
        let known = |v: u64| (self.floor..=self.revision).contains(&v);
        match have {
            Have::At(v) if v == self.revision => None,
            Have::At(since) if known(since) => {
                let late: Vec<_> = self
                    .changed
                    .iter()
                    .filter(|(_, rev)| **rev > since)
                    .map(|(&at, _)| (at, space.get(at)))
                    .take(MOST_CHANGES + 1)
                    .collect();
                if late.len() > MOST_CHANGES {
                    return self.page(space, self.revision, None, room, name);
                }
                let runs = runs_of(&late);
                // 头一个装不下也发，否则一次大破坏永远送不出去。
                if runs > room.runs && room.used {
                    return None;
                }
                room.take(runs);
                Some(BlockUpdate::Changes {
                    since,
                    blocks: named(&late, name),
                })
            }
            Have::Partial { base, after } if known(base) => {
                self.page(space, base, Some(after), room, name)
            }
            _ => self.page(space, self.revision, None, room, name),
        }
    }

    fn page(
        &mut self,
        space: &Space,
        base: u64,
        after: Option<[Coord; 3]>,
        room: &mut Room,
        name: &dyn Fn(BlockId) -> String,
    ) -> Option<BlockUpdate> {
        if room.runs == 0 {
            return None;
        }
        let all = self.sorted.get_or_insert_with(|| Arc::new(space.cells()));
        let from = after.map_or(0, |[x, y, z]| {
            all.partition_point(|(p, _)| *p <= BlockPos::new(x, y, z))
        });
        let rest = &all[from..];
        let (mut len, mut runs) = (0, 0);
        while len < rest.len().min(PAGE_CELLS) {
            let more = usize::from(len == 0 || !follows(rest[len - 1], rest[len]));
            if runs + more > room.runs {
                break;
            }
            runs += more;
            len += 1;
        }
        room.take(runs);
        Some(BlockUpdate::Page {
            base,
            after,
            last: len == rest.len(),
            blocks: named(&rest[..len], name),
        })
    }
}

impl Room {
    fn take(&mut self, runs: usize) {
        self.runs = self.runs.saturating_sub(runs);
        self.used = true;
    }
}

/// `b` 能不能和 `a` 记在同一段里：同一种方块，沿 z 紧挨着。
fn follows(a: (BlockPos, BlockId), b: (BlockPos, BlockId)) -> bool {
    a.1 == b.1 && a.0.x == b.0.x && a.0.y == b.0.y && a.0.z + 1 == b.0.z
}

fn runs_of(cells: &[(BlockPos, BlockId)]) -> usize {
    let joined = cells.windows(2).filter(|w| follows(w[0], w[1])).count();
    cells.len() - joined
}

fn named(cells: &[(BlockPos, BlockId)], name: &dyn Fn(BlockId) -> String) -> VehicleBlocks {
    let mut out = VehicleBlocks::default();
    let mut index = BTreeMap::new();
    for &(p, block) in cells {
        let i = *index.entry(block).or_insert_with(|| {
            out.names.push(name(block));
            (out.names.len() - 1) as u16
        });
        out.cells.push(([p.x, p.y, p.z], i));
    }
    out
}
