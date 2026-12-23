//! 生命谐质祭坛：生质反应釜贴着二级祭坛核心，符文摆在核心周围，进场就在灌空白符文。

use crate::hosted::{at, settle};
use anyhow::Result;
use mw_network::authority::Scene;

/// 核心离出生点几格。
const Z: i32 = -5;

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    scene.put(at(0, 1, Z), "life_altar_core_t2")?;
    scene.put(at(-1, 1, Z), "life_reactor")?;
    for x in -1..=1 {
        scene.put(at(x, 1, Z - 1), "life_altar_rune_capacity")?;
    }
    scene.put(at(1, 1, Z), "life_altar_rune_speed")?;
    settle(scene, 10)?;
    scene.feed(at(-1, 1, Z), "organic_waste", 64)?;
    scene.feed(at(0, 1, Z), "stone", 8)?;
    settle(scene, 10)?;
    let core = at(0, 1, Z);
    scene.press(core, "life_rune_blank")?;
    settle(scene, 10)?;
    Ok(())
}
