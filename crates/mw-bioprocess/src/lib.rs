//! 神经机架的布局规则：数据链路、供养回路，以及一组机架合起来给库网多少算力和订单调度路数。
//!
//! - 紧挨着摆的机架走同一条供养回路：回路里够 [`LOOP_BONUS_SIZE`] 台时循环液用得足，每台多给算力；
//!   回路里任何一台停了（缺营养液、废液排不出、缺电），整条回路一起停。留一格空隙就分成两条回路。
//! - 回路里只要有一台够得着汇聚交换机柜，或够得着已经接上数据的机架，整条回路就接上了。
//! - 纯计算，没有时间和随机数；机架在不在干活由调用方给出。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

use std::collections::BTreeSet;

use mw_coord::Coord;

mod route;

pub use route::{route_profile, BioRouteProfile};

/// 方块坐标。
pub type Pos = [Coord; 3];

/// 一台接上数据、在干活的机架给多少算力（暂定）。服务器机柜是 2，光互连是 6。
pub const UNITS_PER_RACK: u32 = 1;
/// 一台给多少路订单调度（暂定）。服务器机柜四台才合一路。
pub const SLOTS_PER_RACK: u32 = 2;
/// 一条回路够这么多台，每台多给 [`LOOP_BONUS_UNITS`] 算力（暂定）。
pub const LOOP_BONUS_SIZE: usize = 4;
/// 大回路里每台多给的算力（暂定）。
pub const LOOP_BONUS_UNITS: u32 = 1;
/// 一根数据线最长几格：两端坐标三轴距离之和（暂定）。
pub const DATA_REACH: u64 = 4;
/// 一台交换机柜带得动几条回路（暂定）。
pub const LOOPS_PER_SWITCH: usize = 4;

/// 一间机房里神经机架的账。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// 机架总数。
    pub racks: u32,
    /// 在出算力的机架数。
    pub working: u32,
    /// 供养回路条数。
    pub loops: u32,
    /// 因为有一台停了而整条停掉的回路数。
    pub halted: u32,
    /// 没接上数据的回路数。
    pub unlinked: u32,
    /// 给库网的算力份数。
    pub units: u32,
    /// 给库网的订单调度路数。
    pub slots: u32,
}

fn distance(a: Pos, b: Pos) -> u64 {
    (0..3).fold(0u64, |sum, i| sum.saturating_add(a[i].abs_diff(b[i])))
}

/// 把机架按供养回路分组：三轴距离之和为 1 的算紧挨着。组和组内都按坐标排。
pub fn loops(racks: &BTreeSet<Pos>) -> Vec<Vec<Pos>> {
    let mut left = racks.clone();
    let mut out = Vec::new();
    while let Some(first) = left.pop_first() {
        let mut group = vec![first];
        let mut next = 0;
        while next < group.len() {
            let from = group[next];
            next += 1;
            let near: Vec<Pos> = left
                .iter()
                .copied()
                .filter(|&p| distance(from, p) == 1)
                .collect();
            for p in near {
                left.remove(&p);
                group.push(p);
            }
        }
        group.sort_unstable();
        out.push(group);
    }
    out
}

/// 同一间机房里的交换机柜和神经机架合起来的账。
pub fn tally(
    switches: &BTreeSet<Pos>,
    racks: &BTreeSet<Pos>,
    running: impl Fn(Pos) -> bool,
) -> Tally {
    let groups = loops(racks);
    let mut out = Tally {
        racks: racks.len() as u32,
        loops: groups.len() as u32,
        ..Tally::default()
    };
    let mut ends: Vec<Pos> = switches.iter().copied().collect();
    let mut waiting: Vec<&Vec<Pos>> = groups.iter().collect();
    let mut linked = Vec::new();
    let mut ports = switches.len() * LOOPS_PER_SWITCH;
    // 一轮轮往外接：够得着交换机柜或已接上回路的先占口。
    while ports > 0 {
        let reach = |g: &&Vec<Pos>| {
            g.iter()
                .any(|&p| ends.iter().any(|&e| distance(e, p) <= DATA_REACH))
        };
        let Some(i) = waiting.iter().position(reach) else {
            break;
        };
        let group = waiting.remove(i);
        ends.extend(group.iter().copied());
        linked.push(group);
        ports -= 1;
    }
    out.unlinked = waiting.len() as u32;
    for group in linked {
        if !group.iter().all(|&p| running(p)) {
            out.halted += 1;
            continue;
        }
        let n = group.len() as u32;
        let bonus = if group.len() >= LOOP_BONUS_SIZE {
            LOOP_BONUS_UNITS
        } else {
            0
        };
        out.working += n;
        out.units += n * (UNITS_PER_RACK + bonus);
        out.slots += n * SLOTS_PER_RACK;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(z: Coord, xs: &[Coord]) -> BTreeSet<Pos> {
        xs.iter().map(|&x| [x, 1, z]).collect()
    }

    /// 手算：八台一排是一条大回路，每台 1+1 份算力；分成两组四台结果一样，
    /// 但停一台时只丢半数；分成四组两台没有加成。
    #[test]
    fn one_big_loop_saves_but_stops_together() {
        let switch = row(0, &[0]);
        let one = row(1, &[0, 1, 2, 3, 4, 5, 6, 7]);
        let two = row(1, &[0, 1, 2, 3, 5, 6, 7, 8]);
        let four = row(1, &[0, 1, 3, 4, 6, 7, 9, 10]);
        let all = |r: &BTreeSet<Pos>| tally(&switch, r, |_| true);
        assert_eq!((all(&one).units, all(&one).loops), (16, 1));
        assert_eq!((all(&two).units, all(&two).loops), (16, 2));
        assert_eq!((all(&four).units, all(&four).loops), (8, 4));
        let but_one = |r: &BTreeSet<Pos>| tally(&switch, r, |p| p[0] != 0);
        assert_eq!((but_one(&one).units, but_one(&one).halted), (0, 1));
        assert_eq!((but_one(&two).units, but_one(&two).halted), (8, 1));
    }

    /// 数据线接力：第二条回路够不着交换机柜，经第一条接上；离得太远的接不上。
    #[test]
    fn loops_pass_data_on_within_reach() {
        let switch = row(0, &[0]);
        let near = row(1, &[1, 2, 5, 6, 20]);
        let t = tally(&switch, &near, |_| true);
        assert_eq!((t.loops, t.unlinked, t.working, t.slots), (3, 1, 4, 8));
        assert_eq!(tally(&BTreeSet::new(), &near, |_| true).unlinked, 3);
    }

    #[test]
    fn a_switch_has_only_so_many_ports() {
        let switch = row(0, &[0]);
        let apart = row(1, &[0, 2, 4, 6, 8, 10]);
        let t = tally(&switch, &apart, |_| true);
        assert_eq!((t.loops, t.working, t.unlinked), (6, 4, 2));
    }
}
