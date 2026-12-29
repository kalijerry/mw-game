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

/// 挖在重力下落方块下方时的塌方加价（秒）。
const FALL_BELOW: f32 = 12.0;
/// 紧邻重力下落方块侧向挖掘时的加价（秒）。
const FALL_SIDE: f32 = 3.0;
/// 重力下落方块正上方还有一层下落方块时的额外叠层加价（秒）。
const FALL_STACK: f32 = 6.0;

/// 按名称兜底判断重力下落方块（兼容未标记 `falling` 的砂砾定义）。
pub(crate) fn is_falling_name(name: &str) -> bool {
    let key = crate::rigs::strip_ns(name);
    matches!(key, "sand" | "red_sand" | "gravel")
}

/// 挖掘一格时因上方或侧方存在重力下落方块而增加的塌方代价（秒）。
pub(crate) fn collapse_penalty(
    above_falling: bool,
    upper_falling: bool,
    side_falling: usize,
) -> f32 {
    let mut extra = FALL_SIDE * side_falling as f32;
    if above_falling {
        extra += FALL_BELOW;
        if upper_falling {
            extra += FALL_STACK;
        }
    }
    extra
}

/// 下跳 `k` 格（1..=3）的额外代价（秒）：鼓励走一格台阶，避免在洞穴/坡边连续跳深坑摔死。
pub(crate) fn drop_cost(k: i32) -> f32 {
    match k {
        ..=1 => 0.15,
        2 => 1.2,
        _ => 3.5,
    }
}

/// 决定单步走位的 `(sneak, sprint)`：
/// 爬高时不蹲（避免卡在 1 格台阶边超时），临崖时不冲刺（避免踩空摔落）。
pub(crate) fn stride_stance(
    drop: bool,
    wet: bool,
    climbing: bool,
    by_cliff: bool,
    run: bool,
    on: f32,
    food: u8,
) -> (bool, bool) {
    let sneak = !drop && !wet && !climbing && by_cliff;
    let sprint = run && !by_cliff && !climbing && on > 0.95 && food > 16;
    (sneak, sprint)
}

impl Map<'_> {
    fn cell(&self, p: BlockPos) -> Cell {
        let Some(id) = self.bot.game.block(p) else {
            return Cell::Never;
        };
        if self.bot.mine.contains(&[p.x, p.y, p.z]) {
            return Cell::Never;
        }
        let cell = *self.cost.borrow_mut().entry(id).or_insert_with(|| {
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
        });
        match cell {
            Cell::Rock(_) if self.bot.in_built(p) => Cell::Never,
            cell => cell,
        }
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

    /// 让这一格空出来要花的秒数。挖开会放出水的加价，会放出岩浆的不挖；
    /// 挖在砂、红沙、砂砾等重力下落方块下方或侧方时显著加价以避开塌方掩埋。
    fn clear(&self, p: BlockPos) -> Option<f32> {
        match self.cell(p) {
            Cell::Open => Some(0.0),
            Cell::Water => Some(1.2),
            Cell::Never => None,
            Cell::Rock(secs) => {
                let mut extra = 0.3;
                let mut side_falling = 0usize;
                for d in SIDES.iter().filter(|d| d[1] >= 0) {
                    let q = p.offset(*d);
                    match self.cell(q) {
                        Cell::Water => extra += 6.0,
                        Cell::Never if !self.solid(q) => return None,
                        _ => {}
                    }
                    if d[1] == 0 && self.bot.is_falling(q) {
                        side_falling += 1;
                    }
                }
                let above_falling = self.bot.is_falling(p.offset([0, 1, 0]));
                let upper_falling = self.bot.is_falling(p.offset([0, 2, 0]));
                extra += collapse_penalty(above_falling, upper_falling, side_falling);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_falling_names_with_or_without_namespace() {
        for name in ["sand", "base:sand", "red_sand", "base:red_sand", "gravel"] {
            assert!(is_falling_name(name), "{name}");
        }
        for name in ["sandstone", "base:stone", "dirt", "cobble"] {
            assert!(!is_falling_name(name), "{name}");
        }
    }

    #[test]
    fn collapse_penalty_heavily_penalizes_overhead_and_stacked_sand() {
        assert_eq!(collapse_penalty(false, false, 0), 0.0);
        assert_eq!(collapse_penalty(false, true, 0), 0.0);
        assert_eq!(collapse_penalty(false, false, 2), 6.0);
        assert!(collapse_penalty(true, false, 0) >= 12.0);
        assert!(collapse_penalty(true, true, 0) > collapse_penalty(true, false, 0));
        assert!(
            collapse_penalty(true, false, 1) > collapse_penalty(true, false, 0),
            "侧向邻接砂层应叠加惩罚"
        );
    }

    #[test]
    fn drop_cost_penalizes_multi_block_drops() {
        assert_eq!(drop_cost(1), 0.15);
        assert!(drop_cost(2) > drop_cost(1) * 4.0);
        assert!(drop_cost(3) > drop_cost(2) * 2.0);
    }

    #[test]
    fn stride_stance_disables_sneak_on_climb_and_sprint_on_cliff() {
        // 平地临崖：蹲行保命且禁冲刺。
        assert_eq!(
            stride_stance(false, false, false, true, true, 1.0, 20),
            (true, false)
        );
        // 临崖爬台阶：不蹲不冲刺，避免卡边超时。
        assert_eq!(
            stride_stance(false, false, true, true, true, 1.0, 20),
            (false, false)
        );
        // 安全平地且饱食：正常冲刺。
        assert_eq!(
            stride_stance(false, false, false, false, true, 1.0, 20),
            (false, true)
        );
        // 下落或水中：不蹲。
        assert_eq!(
            stride_stance(true, false, false, true, false, 1.0, 20),
            (false, false)
        );
        assert_eq!(
            stride_stance(false, true, false, true, false, 1.0, 20),
            (false, false)
        );
    }
}
