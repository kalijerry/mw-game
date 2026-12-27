//! 无线链路规则：塔和塔之间通不通、能传什么、谁干扰谁。
//!
//! 只算坐标、高度、地形格数和频道，不依赖世界、机器或界面；相同输入得到相同结果。
//! 宿主给出每座天线和它们之间挡着几格实心方块，[`solve`] 给出链路图。
#![warn(missing_docs)]

mod path;

pub use path::line_cells;

use mw_coord::{dist_sq, Coord};
use std::collections::{BTreeMap, BTreeSet};

/// 世界格子。
pub type Cell = [Coord; 3];

/// 同频段同频道的两座塔离得不超过这么远，就互相干扰，两座都停。
pub const JAM_RADIUS: i64 = 48;
/// 每个频段可分的频道数。
pub const CHANNELS: u8 = 4;

/// 频段：频率越高带宽越大、距离越短、越怕遮挡。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Band {
    /// 低频：绕得过山丘，只够遥测。
    Low,
    /// 中频：少量遮挡，可遥控。
    Mid,
    /// 高频：必须直视，带宽最大。
    High,
}

/// 天线大小：大天线传得远一倍，小天线造价低。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// 鞭状天线。
    Whip,
    /// 抛物面天线。
    Dish,
}

/// 链路能传的内容，从少到多。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Payload {
    /// 只能看读数。
    Telemetry,
    /// 还能下启停命令。
    Command,
    /// 还能做地下雷达这样的大数据量请求。
    Survey,
}

impl Band {
    /// 鞭状天线的最远距离（格）。
    pub fn range(self) -> i64 {
        match self {
            Self::Low => 512,
            Self::Mid => 320,
            Self::High => 192,
        }
    }

    /// 容许挡在直线上的实心格数。
    pub fn obstruction(self) -> u32 {
        match self {
            Self::Low => 32,
            Self::Mid => 4,
            Self::High => 0,
        }
    }

    /// 这个频段带得动的内容。
    pub fn payload(self) -> Payload {
        match self {
            Self::Low => Payload::Telemetry,
            Self::Mid => Payload::Command,
            Self::High => Payload::Survey,
        }
    }
}

/// 一座天线。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Antenna {
    /// 所在格子。
    pub at: Cell,
    /// 频段。
    pub band: Band,
    /// 大小。
    pub size: Size,
    /// 频道，`0..CHANNELS`。
    pub channel: u8,
}

/// 两座天线之间的最远距离；大天线占一端加一半，两端都大翻倍。
pub fn reach(a: &Antenna, b: &Antenna) -> i64 {
    let dishes = [a, b].iter().filter(|x| x.size == Size::Dish).count() as i64;
    a.band.range() * (2 + dishes) / 2
}

/// 是否在彼此够得着的距离内且频段相同（不看地形和干扰）。
pub fn in_range(a: &Antenna, b: &Antenna) -> bool {
    let r = reach(a, b);
    a.band == b.band && a.at != b.at && dist_sq(a.at, b.at) <= r * r
}

/// 被同频邻居干扰的天线（下标）。
pub fn jammed(all: &[Antenna]) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    for (i, a) in all.iter().enumerate() {
        for (j, b) in all.iter().enumerate().skip(i + 1) {
            if a.band == b.band
                && a.channel == b.channel
                && dist_sq(a.at, b.at) <= JAM_RADIUS * JAM_RADIUS
            {
                out.extend([i, j]);
            }
        }
    }
    out
}

/// 从 `sources`（下标）出发经中继能到的天线，以及沿途最好的可传内容。
///
/// `blocked(i, j)` 回答两座天线之间挡着几格实心方块；`None` 表示路线还没勘测完，当作不通。
/// 一条路能传的内容取决于最弱的一段；有多条路时取最好的一条。
pub fn solve(
    all: &[Antenna],
    sources: &[usize],
    blocked: impl Fn(usize, usize) -> Option<u32>,
) -> BTreeMap<usize, Payload> {
    let jam = jammed(all);
    let link = |i: usize, j: usize| -> Option<Payload> {
        let (a, b) = (&all[i], &all[j]);
        if !in_range(a, b) || jam.contains(&i) || jam.contains(&j) {
            return None;
        }
        (blocked(i, j)? <= a.band.obstruction()).then(|| a.band.payload())
    };
    let mut best: BTreeMap<usize, Payload> = BTreeMap::new();
    for &s in sources {
        if s < all.len() && !jam.contains(&s) {
            best.insert(s, all[s].band.payload());
        }
    }
    let mut changed = true;
    while changed {
        changed = false;
        let known: Vec<(usize, Payload)> = best.iter().map(|(&i, &p)| (i, p)).collect();
        for (i, have) in known {
            for j in 0..all.len() {
                let Some(hop) = link(i, j) else { continue };
                let through = have.min(hop);
                if best.get(&j).is_none_or(|&old| old < through) {
                    best.insert(j, through);
                    changed = true;
                }
            }
        }
    }
    best
}
