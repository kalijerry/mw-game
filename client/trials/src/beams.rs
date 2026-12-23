//! 光束传能：左边秸秆炉贴着第一座中继，隔八格射到第二座，再接线缆给析谐炉供电。

use crate::hosted::{at, settle};
use anyhow::Result;
use mw_network::authority::Scene;

/// 光路所在的行。
const Z: i32 = -7;

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    scene.put(at(-5, 1, Z), "chaff_burner")?;
    scene.put(at(-5, 1, Z + 1), "chest")?;
    scene.fill(at(-5, 1, Z + 1), 0, "straw", 64)?;
    // 中继放下时朝东，正好对着第二座。
    scene.put(at(-4, 1, Z), "beam_relay")?;
    scene.put(at(4, 1, Z), "beam_relay")?;
    scene.put(at(5, 1, Z), "cable")?;
    scene.put(at(6, 1, Z), "essence_furnace")?;
    scene.feed(at(6, 1, Z), "log", 32)?;
    settle(scene, 60)?;
    Ok(())
}
