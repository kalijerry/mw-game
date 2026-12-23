//! 区域种植：秸秆炉经线缆供电，装置把周围的耕地种满；旁边箱子里放着种子。

use crate::hosted::{at, settle};
use anyhow::Result;
use mw_network::authority::Scene;

/// 装置所在的行。
const Z: i32 = -10;

fn chest(scene: &mut Scene<'_>, x: i32, z: i32, item: &str) -> Result<()> {
    scene.put(at(x, 1, z), "chest")?;
    scene.fill(at(x, 1, z), 0, item, 64)
}

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    // 耕地在装置下面一层的周围。
    for x in -4..=4 {
        for z in -4..=4 {
            scene.put(at(x, 0, Z + z), "farmland")?;
        }
    }
    scene.put(at(0, 0, Z), "stone")?;
    scene.put(at(0, 1, Z), "area_planter")?;
    chest(scene, 1, Z, "seed_wheat")?;
    scene.put(at(0, 1, Z - 1), "cable")?;
    scene.put(at(0, 1, Z - 2), "chaff_burner")?;
    chest(scene, 1, Z - 2, "straw")?;
    settle(scene, 60)?;
    Ok(())
}
