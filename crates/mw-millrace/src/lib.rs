//! 水渠送水：给一张水渠格子表，算每架轮子分到多少水、落多深。
//!
//! 本包不认识方块和机器，调用方把世界翻成 [`Cell`] 表交给 [`solve`]。结果只由这张表决定，
//! 与调用顺序和频率无关。规则：
//! - 水从引水口出发，只能走到同高的四邻、正下方，或低一格的四邻，不会往高处走。
//! - 一格有几条下游就平分水量，上游岔出去的支渠会分走下游的水。
//! - 土渠每格渗掉 [`SEEP`]，衬砌渠不渗。
//! - 轮子的落差是上一架轮子（或引水口）到它的高度差，最多记 [`MAX_DROP`] 层；
//!   所以一条渠上的几架轮子分的是同一段总落差。
//! - 很久不下雨时按 [`Drought`] 减出力，上游的蓄水池推迟这一刻。
#![forbid(unsafe_code)]

use mw_coord::Coord;
use std::collections::{BTreeMap, BTreeSet};

/// 格子坐标（x、y、z）。
pub type Pos = [Coord; 3];

/// 水量以千分之一份计。引水口旁一格水源给这么多。
pub const PER_SPRING: u64 = 6_000;
/// 一个引水口最多按几格水源算。
pub const MAX_SPRINGS: u8 = 2;
/// 土渠每格渗掉的水量。
pub const SEEP: u64 = 250;
/// 一架轮子最多吃到几层落差。
pub const MAX_DROP: u64 = 3;
/// 一架轮子的最大出力。
pub const MAX_OUTPUT: u64 = 60;

/// 水渠里的一格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// 土渠；`springs` 是挨着它的水源格数，大于零就是引水口。
    Earth { springs: u8 },
    /// 衬砌渠。
    Lined { springs: u8 },
    /// 蓄水池：不渗，枯水时让下游多撑一阵。
    Pond { springs: u8 },
    /// 轮子：水从它身上过。
    Wheel,
}

impl Cell {
    fn springs(self) -> u8 {
        match self {
            Cell::Earth { springs } | Cell::Lined { springs } | Cell::Pond { springs } => {
                springs.min(MAX_SPRINGS)
            }
            Cell::Wheel => 0,
        }
    }
}

/// 一架轮子拿到的水。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Supply {
    /// 经过它的水量，千分之一份。
    pub flow: u64,
    /// 落差层数。
    pub drop: u64,
    /// 上游蓄水池的格数。
    pub ponds: u64,
}

impl Supply {
    /// 出力：水量份数乘落差再乘四，封顶 [`MAX_OUTPUT`]。一格水源落一层就带得动一台机器。
    pub fn output(self) -> u64 {
        (self.flow * self.drop * 4 / 1_000).min(MAX_OUTPUT)
    }
}

/// 水能从 `from` 流进去的格子。
pub fn downstream([x, y, z]: Pos) -> [Pos; 9] {
    let side = |dy: Coord| {
        [
            [x + 1, y + dy, z],
            [x - 1, y + dy, z],
            [x, y + dy, z + 1],
            [x, y + dy, z - 1],
        ]
    };
    let [a, b, c, d] = side(0);
    let [e, f, g, h] = side(-1);
    [a, b, c, d, [x, y - 1, z], e, f, g, h]
}

/// 算出表里每架轮子拿到的水。
pub fn solve(cells: &BTreeMap<Pos, Cell>) -> BTreeMap<Pos, Supply> {
    // 离引水口的步数：水只往步数更大的格子走，所以没有回路。
    let mut order: Vec<Pos> = cells
        .iter()
        .filter(|(_, c)| c.springs() > 0)
        .map(|(&p, _)| p)
        .collect();
    let mut steps: BTreeMap<Pos, u32> = order.iter().map(|&p| (p, 0)).collect();
    let mut next = 0;
    while let Some(&p) = order.get(next) {
        next += 1;
        for q in downstream(p) {
            if cells.contains_key(&q) && !steps.contains_key(&q) {
                steps.insert(q, steps[&p] + 1);
                order.push(q);
            }
        }
    }
    // 流到这一格的水量和上一架轮子的高度。
    let mut water: BTreeMap<Pos, (u64, Coord)> = order
        .iter()
        .filter(|&&p| cells[&p].springs() > 0)
        .map(|&p| (p, (u64::from(cells[&p].springs()) * PER_SPRING, p[1])))
        .collect();
    let mut wheels = BTreeMap::new();
    for &p in &order {
        let Some(&(mut flow, mut head)) = water.get(&p) else {
            continue;
        };
        match cells[&p] {
            Cell::Earth { .. } => flow = flow.saturating_sub(SEEP),
            Cell::Lined { .. } | Cell::Pond { .. } => {}
            Cell::Wheel => {
                let drop = u64::try_from(head - p[1]).unwrap_or(0).min(MAX_DROP);
                let ponds = ponds_above(cells, &steps, p);
                wheels.insert(p, Supply { flow, drop, ponds });
                head = p[1];
            }
        }
        let ahead: Vec<Pos> = downstream(p)
            .into_iter()
            .filter(|q| steps.get(q) == Some(&(steps[&p] + 1)))
            .collect();
        for q in &ahead {
            let share = flow / ahead.len() as u64;
            let slot = water.entry(*q).or_insert((0, head));
            slot.0 += share;
            slot.1 = slot.1.max(head);
        }
    }
    wheels
}

/// 沿水路往回能走到多少格蓄水池。
fn ponds_above(cells: &BTreeMap<Pos, Cell>, steps: &BTreeMap<Pos, u32>, wheel: Pos) -> u64 {
    let mut seen = BTreeSet::from([wheel]);
    let mut queue = vec![wheel];
    let mut ponds = 0;
    while let Some([x, y, z]) = queue.pop() {
        // 上游只会在同高、正上方或高一格。
        let back = downstream([x, y, z]).map(|q| [q[0], 2 * y - q[1], q[2]]);
        for q in back {
            let feeds = steps.get(&q).is_some_and(|&s| s + 1 == steps[&[x, y, z]]);
            if feeds && seen.insert(q) {
                ponds += u64::from(matches!(cells[&q], Cell::Pond { .. }));
                queue.push(q);
            }
        }
    }
    ponds
}

/// 枯水规则：很久不下雨后引水变少，蓄水池能顶一阵。下雨就复原。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drought {
    /// 多久没下雨算枯水，毫秒。
    pub after_ms: u64,
    /// 每格蓄水池多撑的时间，毫秒。
    pub pond_ms: u64,
    /// 最多按几格蓄水池算。
    pub max_ponds: u64,
    /// 枯水时的出力百分比；100 等于关掉。
    pub percent: u64,
}

impl Drought {
    /// 已经 `dry_ms` 毫秒没下雨时，这架轮子的出力。
    pub fn output(&self, supply: Supply, dry_ms: u64) -> u64 {
        let held = supply
            .ponds
            .min(self.max_ponds)
            .saturating_mul(self.pond_ms);
        if dry_ms > self.after_ms.saturating_add(held) {
            supply.output() * self.percent.min(100) / 100
        } else {
            supply.output()
        }
    }
}
