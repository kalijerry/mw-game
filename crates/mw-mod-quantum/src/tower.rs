//! 从控制柜往下数制冷级和芯片座，再看周围的屏蔽板和大电机。

use mw_quantum::Machine;
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 芯片座最多接几个。
const MAX_MOUNTS: i32 = 4;
/// 每个方向这么多格以内的大电机会吵到芯片。
const NOISE_REACH: i64 = 8;

/// 塔的一部分，或吵到它的设备。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// 控制柜。
    Cabinet(Machine),
    /// 一级制冷。
    Stage,
    /// 芯片座。
    Mount,
    /// 屏蔽板。
    Shield,
    /// 大电机、起重机一类。
    Noisy,
}

/// 数出来的塔。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tower {
    pub stages: u64,
    pub mounts: u64,
    pub shields: u64,
    pub noisy: u64,
}

pub(crate) fn survey(at: BlockPos, machine: Machine, parts: &BTreeMap<BlockPos, Part>) -> Tower {
    let is = |p: BlockPos, part: Part| parts.get(&p) == Some(&part);
    let below = |n: i32| at.offset([0, -n, 0]);
    // 多摞的制冷级不算，芯片座要紧接在最冷一级下面。
    let want = machine.stages() as i32;
    let stages = (1..=want)
        .take_while(|&n| is(below(n), Part::Stage))
        .count() as i32;
    let mounts = (1..=MAX_MOUNTS)
        .take_while(|&n| stages == want && is(below(stages + n), Part::Mount))
        .count() as i32;
    let levels: Vec<BlockPos> = (1..=mounts).map(|n| below(stages + n)).collect();
    let ring = (0..9)
        .map(|i| [i / 3 - 1, 0, i % 3 - 1])
        .filter(|d| *d != [0; 3]);
    let shields = levels
        .iter()
        .flat_map(|m| ring.clone().map(|d| m.offset(d)))
        .filter(|&p| is(p, Part::Shield))
        .count() as u64;
    let near = |a: BlockPos, b: BlockPos| {
        let far = |x: mw_world::Coord, y: mw_world::Coord| (x - y).abs() > NOISE_REACH;
        !(far(a.x, b.x) || far(a.y, b.y) || far(a.z, b.z))
    };
    let noisy = levels.first().map_or(0, |&chip| {
        let all = parts.iter().filter(|(_, part)| **part == Part::Noisy);
        all.filter(|(&p, _)| near(p, chip)).count() as u64
    });
    Tower {
        stages: stages as u64,
        mounts: mounts as u64,
        shields,
        noisy,
    }
}
