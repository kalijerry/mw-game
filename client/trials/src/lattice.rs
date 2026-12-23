//! 元胞阵：阵核上方摆几个图形，阵核贴着线缆给析谐炉供电。

use crate::hosted::{at, settle};
use anyhow::Result;
use mw_network::authority::Scene;

/// 阵核所在的行。
const Z: i32 = -9;
/// 阵面上的初始图形（相对阵核的 x、z）：两个静物和一个摆动物。
const PATTERN: [(i32, i32); 11] = [
    (-4, -4),
    (-3, -4),
    (-4, -3),
    (-3, -3),
    (2, 2),
    (3, 2),
    (2, 3),
    (3, 3),
    (2, -3),
    (3, -3),
    (4, -3),
];

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    scene.put(at(0, 1, Z), "lattice_core")?;
    scene.put(at(1, 1, Z), "cable")?;
    scene.put(at(2, 1, Z), "essence_furnace")?;
    for (x, z) in PATTERN {
        scene.put(at(x, 2, Z + z), "lattice_cell")?;
    }
    scene.feed(at(2, 1, Z), "log", 32)?;
    settle(scene, 60)?;
    Ok(())
}
