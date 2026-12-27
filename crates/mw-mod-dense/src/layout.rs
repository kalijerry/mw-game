//! 看设备周围：贴着几座去应力炉，附近有几台磁敏设备、几块屏蔽板。

use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 会让约束场变歪、也怕这个场的设备。
pub const SENSITIVE: [&str; 8] = [
    "base:quantum_cabinet",
    "base:quantum_annealer",
    "base:interferometer",
    "base:laser_cutter",
    "base:laser_welder",
    "base:crystal_puller_t5",
    "base:coating_chamber",
    "base:motor_test_bench",
];
/// 每个方向这么多格以内的磁敏设备都算。
const FIELD_REACH: i64 = 6;
/// 屏蔽板要放在炉边这么多格以内。
const SHIELD_REACH: i64 = 2;

/// 跟踪的一格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Press,
    Furnace,
    Oven,
    Shield,
    Sensitive,
}

fn within(a: BlockPos, b: BlockPos, reach: i64) -> bool {
    let near = |x: mw_world::Coord, y: mw_world::Coord| (x - y).abs() <= reach;
    near(a.x, b.x) && near(a.y, b.y) && near(a.z, b.z)
}

fn count(parts: &BTreeMap<BlockPos, Part>, part: Part, near: impl Fn(BlockPos) -> bool) -> u32 {
    let found = parts.iter().filter(|(&p, &k)| k == part && near(p));
    found.count() as u32
}

/// 贴着压机的去应力炉。
pub(crate) fn ovens(at: BlockPos, parts: &BTreeMap<BlockPos, Part>) -> u32 {
    let touches = |p: BlockPos| {
        let steps = (p.x - at.x).abs() + (p.y - at.y).abs() + (p.z - at.z).abs();
        steps == 1
    };
    count(parts, Part::Oven, touches)
}

/// 炉子附近的磁敏设备和炉边的屏蔽板。
pub(crate) fn field(at: BlockPos, parts: &BTreeMap<BlockPos, Part>) -> (u32, u32) {
    let sensitive = count(parts, Part::Sensitive, |p| within(p, at, FIELD_REACH));
    let shields = count(parts, Part::Shield, |p| within(p, at, SHIELD_REACH));
    (sensitive, shields)
}
