//! 织物装备：缝纫台缝工装；富集台贴着析谐炉取刚出矿晶，旁边一台粉碎机。

use crate::hosted::{at, settle};
use anyhow::Result;
use mw_network::authority::Scene;

/// 这一排离出生点几格。
const Z: i32 = -4;

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    scene.put(at(0, 1, Z), "enrich_table")?;
    scene.put(at(-1, 1, Z), "essence_furnace")?;
    scene.put(at(3, 1, Z), "sewing_table")?;
    scene.put(at(5, 1, Z), "dye_vat")?;
    scene.put(at(1, 1, Z - 1), "crusher")?;
    for x in -2..=0 {
        scene.put(at(x, 1, Z - 1), "cable")?;
    }
    for x in 0..=1 {
        scene.put(at(x, 1, Z - 2), "cable")?;
    }
    scene.put(at(-2, 1, Z - 2), "generator")?;
    scene.put(at(-1, 1, Z - 2), "cable")?;
    settle(scene, 10)?;
    scene.fuel(at(-2, 1, Z - 2), "coal", 16)?;
    scene.feed(at(-1, 1, Z), "iron_ingot", 16)?;
    settle(scene, 10)?;
    Ok(())
}
