//! 热线的运行态：规则层的整条线，加上每台设备在世界里的样子，按游戏整秒推进。

use crate::ids::HotIds;
use crate::row::Row;
use mw_decay::{Goods, Kind, Line, Site};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 还没被宿主取走的进展，报给任务书；不存档。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Milestones {
    /// 打完的靶。
    pub shots: u32,
    /// 冷却足够的厚靶。
    pub thick: u32,
    /// 分离完的批次。
    pub splits: u32,
    /// 稳定化的批次。
    pub fixed: u32,
    /// 锁存柜攒够放行的批次。
    pub latched: u32,
    /// 打满最长时间的靶。
    pub long: u32,
}

#[derive(Default)]
pub(crate) struct Shared {
    pub line: Line,
    pub rows: BTreeMap<BlockPos, Row>,
    pub last_s: u64,
    pub milestones: Milestones,
}

pub(crate) fn key(p: BlockPos) -> Site {
    [p.x, p.y, p.z]
}

fn pos(s: Site) -> BlockPos {
    BlockPos::new(s[0], s[1], s[2])
}

impl Shared {
    /// 这台或它通得到的下家有货没搬走。
    pub fn blocked(&self, at: BlockPos) -> bool {
        self.rows.get(&at).is_some_and(|row| {
            let next = row.reach.keys().filter_map(|p| self.rows.get(p));
            !row.owed.is_empty() || next.into_iter().any(|r| !r.owed.is_empty())
        })
    }

    /// 走到 `now_ms` 为止的每个整秒；供电是上一次求解记下的。
    pub fn elapse(&mut self, now_ms: u64, ids: &HotIds) {
        let now_s = now_ms / 1_000;
        while self.last_s < now_s {
            let supply: BTreeMap<Site, _> = (self.line.cells.iter())
                .filter_map(|(&at, cell)| {
                    let row = self.rows.get(&pos(at))?;
                    Some((at, row.supply(cell.kind, self.blocked(pos(at)), ids)))
                })
                .collect();
            let of = |at: Site| supply.get(&at).copied().unwrap_or_default();
            if self.line.is_still(of) {
                self.last_s = now_s;
                break;
            }
            self.last_s += 1;
            let before = self.totals();
            let mut done = Vec::new();
            let rows = &self.rows;
            self.line.second(
                self.last_s,
                of,
                |from, to| rows.get(&pos(from))?.reach.get(&pos(to)).copied(),
                |at, goods| done.push((pos(at), goods)),
            );
            self.count(before, &done);
            for (at, goods) in done {
                if let Some(row) = self.rows.get_mut(&at) {
                    row.settle(goods, ids);
                    row.deliver();
                }
            }
        }
    }

    fn totals(&self) -> [u64; 3] {
        [Kind::Splitter, Kind::Fixer, Kind::Latch].map(|kind| {
            let of = self.line.cells.values().filter(|c| c.kind == kind);
            of.map(|c| c.made).sum()
        })
    }

    fn count(&mut self, before: [u64; 3], done: &[(BlockPos, Goods)]) {
        let after = self.totals();
        let m = &mut self.milestones;
        m.splits += (after[0] - before[0]) as u32;
        m.fixed += (after[1] - before[1]) as u32;
        m.latched += (after[2] - before[2]) as u32;
        for (at, goods) in done {
            if let Goods::SpentTarget(t) = goods {
                m.shots += 1;
                let run = self.line.cells.get(&key(*at)).map(|c| c.run);
                m.long += u32::from(run == Some(mw_decay::Run::Long));
                let cooled = self.rows.get(at).is_some_and(|r| r.coolers >= t.coolers());
                m.thick += u32::from(*t == mw_decay::Thickness::Thick && cooled);
            }
        }
    }
}
