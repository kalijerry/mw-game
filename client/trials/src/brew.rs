//! 熬釜与药剂：熬釜里已经熬好一锅轻足药剂，背包里另有几瓶药可以直接喝。

use crate::hosted::{at, settle};
use anyhow::Result;
use mw_network::authority::Scene;

/// 熬釜离出生点几格。
const Z: i32 = -3;

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    scene.put(at(0, 1, Z), "brew_cauldron")?;
    settle(scene, 10)?;
    scene.feed(at(0, 1, Z), "brew_base_light", 1)?;
    settle(scene, 10)?;
    Ok(())
}
