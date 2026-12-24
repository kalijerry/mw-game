//! 找路：在方块格上搜一条能走、能跳、必要时挖穿或垫一块的路。只算路，不动身子。

use crate::bot::Bot;
use crate::sense::SIDES;
use crate::walk::FILLER;
use glam::Vec3;
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
mod steps;

/// 一次找路最多展开几格。
const MOST_NODES: usize = 40_000;
/// 走一格的秒数。
const PACE: f32 = 0.2;
/// 估价放大几倍：路不一定最短，但搜得快得多。
const HASTE: f32 = 2.0;

/// 一格对走路的人意味着什么。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Cell {
    Open,
    Water,
    /// 挖开要几秒。
    Rock(f32),
    Never,
}

/// 路上的一步。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Step {
    /// 走到哪一格。
    pub to: BlockPos,
    /// 走之前要在这里垫一块。
    pub fill: Option<BlockPos>,
}

type Key = (Coord, Coord, Coord);
/// 每格的最省用时，和从哪一格怎么来的。
type Trail = HashMap<Key, (f32, Option<(Key, Step)>)>;

fn key(p: BlockPos) -> Key {
    (p.x, p.y, p.z)
}

/// 方块中心。
pub fn mid(p: BlockPos) -> Vec3 {
    Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5)
}

struct Map<'a> {
    bot: &'a Bot,
    cost: std::cell::RefCell<HashMap<BlockId, Cell>>,
    filler: u32,
}

impl Map<'_> {
    fn cell(&self, p: BlockPos) -> Cell {
        let Some(id) = self.bot.game.block(p) else {
            return Cell::Never;
        };
        if self.bot.mine.contains(&[p.x, p.y, p.z]) {
            return Cell::Never;
        }
        *self.cost.borrow_mut().entry(id).or_insert_with(|| {
            let reg = self.bot.game.registry();
            let Some(def) = reg.def(id) else {
                return Cell::Never;
            };
            if def.liquid {
                return if def.name.contains("water") {
                    Cell::Water
                } else {
                    Cell::Never
                };
            }
            if !def.solid && reg.submerged_in(id).is_some() {
                return Cell::Water;
            }
            if !def.solid {
                return if def.name.contains("fire") {
                    Cell::Never
                } else {
                    Cell::Open
                };
            }
            self.bot.break_secs(id).map_or(Cell::Never, Cell::Rock)
        })
    }

    /// 站得住：脚下是实心，或人泡在水里。
    fn holds(&self, p: BlockPos) -> bool {
        let below = p.offset([0, -1, 0]);
        self.solid(below) || self.cell(p) == Cell::Water
    }

    fn solid(&self, p: BlockPos) -> bool {
        self.bot
            .game
            .block(p)
            .is_some_and(|b| self.bot.game.registry().is_solid(b))
    }

    /// 让这一格空出来要花的秒数。挖开会放出水的加价，会放出岩浆的不挖。
    fn clear(&self, p: BlockPos) -> Option<f32> {
        match self.cell(p) {
            Cell::Open => Some(0.0),
            Cell::Water => Some(1.2),
            Cell::Never => None,
            Cell::Rock(secs) => {
                let mut extra = 0.3;
                for d in SIDES.iter().filter(|d| d[1] >= 0) {
                    let q = p.offset(*d);
                    match self.cell(q) {
                        Cell::Water => extra += 6.0,
                        Cell::Never if !self.solid(q) => return None,
                        _ => {}
                    }
                }
                Some(secs + extra)
            }
        }
    }

    /// 要踩的那块，前几步开路时会不会先被自己挖掉。来回折着往上爬最容易这样踩空。
    fn undermined(&self, best: &Trail, mut k: Key, to: BlockPos) -> bool {
        let under = to.offset([0, -1, 0]);
        if !self.solid(under) {
            return false;
        }
        let mut above = to.y;
        for _ in 0..12 {
            // 身子占两格，往上跳时头顶再多清一格。
            let tall = if above > k.1 { 2 } else { 1 };
            if (k.0, k.2) == (under.x, under.z) && (k.1..=k.1 + tall).contains(&under.y) {
                return true;
            }
            above = k.1;
            let Some((from, _)) = best.get(&k).and_then(|b| b.1) else {
                return false;
            };
            k = from;
        }
        false
    }
}
