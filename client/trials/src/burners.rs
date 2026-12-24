//! 小型发生器：一排发生器贴着线缆给析谐炉供电，燃料箱摆在各自前面，温差桩两侧是熔岩和水。

use crate::hosted::{at, settle};
use anyhow::Result;
use mw_network::authority::Scene;

/// 线缆所在的行；发生器在它前面一格，燃料箱再前一格。
const Z: i32 = -8;
/// 各发生器的横坐标、方块与燃料箱里的料。
const BURNERS: [(i32, &str, &str); 4] = [
    (-4, "ash_burner", "stone_powder"),
    (-2, "chaff_burner", "straw"),
    (0, "leaf_burner", "leaves"),
    (2, "compost_burner", "organic_waste"),
];

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    for x in -6..=6 {
        scene.put(at(x, 1, Z), "cable")?;
    }
    for (x, block, fuel) in BURNERS {
        scene.put(at(x, 1, Z + 1), block)?;
        scene.put(at(x, 1, Z + 2), "chest")?;
        scene.fill(at(x, 1, Z + 2), 0, fuel, 64)?;
    }
    // 温差桩：贴着线缆，左右各一格熔岩和水。
    scene.put(at(4, 1, Z + 1), "lava")?;
    scene.put(at(6, 1, Z + 1), "water")?;
    scene.put(at(5, 1, Z + 1), "thermal_pile")?;
    // 熔岩和水另外两面用岩石围住，免得漫得满地。
    for (x, z) in [(3, Z + 1), (4, Z + 2), (7, Z + 1), (6, Z + 2)] {
        scene.put(at(x, 1, z), "stone")?;
    }
    // 耗电的一头：析谐炉，从临时燃料里析原木。
    scene.put(at(7, 1, Z), "essence_furnace")?;
    scene.feed(at(7, 1, Z), "log", 32)?;
    settle(scene, 40)?;
    Ok(())
}
