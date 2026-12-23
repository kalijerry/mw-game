//! 小型催化熔炉：成形、接电、备好料，进场就在做合金。

use crate::hosted::{at, settle};
use anyhow::Result;
use mw_network::authority::Scene;
use mw_world::Coord;

/// 控制器的位置：玩家正北，离地两格高。
const FORGE: [i32; 3] = [0, 3, -5];
/// 备几批料：每批钨锭 4、钛锭 4、镍锭 2、催化液 1,000 毫升。
const BATCHES: u32 = 4;

/// 一批的配料。
const INPUTS: [(&str, u32); 3] = [
    ("ingot_tungsten", 4),
    ("ingot_titanium", 4),
    ("ingot_nickel", 2),
];

/// 相对控制器摆放的方块；布局见结构蓝图。
const PARTS: &[([i32; 3], &str)] = &[
    ([0, 0, 0], "catalyst_forge_controller"),
    ([1, 0, 1], "catalyst_forge_shell"),
    ([1, 0, -1], "catalyst_forge_shell"),
    ([-1, 0, 1], "catalyst_forge_shell"),
    ([-1, 0, -1], "catalyst_forge_shell"),
    ([0, 0, -1], "catalyst_forge_shell"),
    ([0, 1, 0], "catalyst_forge_coil_t6"),
    ([0, 2, 0], "catalyst_converge_array"),
    ([-1, 0, 0], "catalyst_forge_item_in"),
    ([1, 0, 0], "catalyst_forge_item_out"),
    ([0, -1, 1], "catalyst_forge_catalyst_in"),
    ([0, -1, -1], "catalyst_forge_residue_out"),
    ([0, -1, 0], "catalyst_forge_energy_port_t6"),
    ([0, -2, 0], "cable_t5"),
    ([1, -2, 0], "cable_t5"),
    ([2, -2, 0], "creative_source"),
];

fn cell(d: [i32; 3]) -> [Coord; 3] {
    at(FORGE[0] + d[0], FORGE[1] + d[1], FORGE[2] + d[2])
}

pub(crate) fn catalyst(scene: &mut Scene<'_>) -> Result<()> {
    for &(d, name) in PARTS {
        scene.put(cell(d), name)?;
    }
    settle(scene, 10)?;
    for (key, n) in INPUTS {
        scene.feed(cell([-1, 0, 0]), key, n * BATCHES)?;
    }
    scene.pour(cell([0, -1, 1]), "catalyst_fluid_t6", 1000 * BATCHES)
}
