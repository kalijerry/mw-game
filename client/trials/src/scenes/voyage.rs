//! 远行舱去远外域采钨：家里搭好舱和收货箱，旁边各摆一个钻机和货运发射台的样子。

use crate::hosted::at;
use anyhow::Result;
use mw_network::authority::Scene;
use mw_voyage::capsule::{self, CONSOLE};
use mw_voyage::structures::{drill_layout, port_layout, CARGO_CONSOLE};

/// 在 `origin` 放下中心方块 `core`，再按相对位置放部件。
fn assemble(
    scene: &mut Scene<'_>,
    origin: [i32; 3],
    core: &str,
    parts: Vec<([i32; 3], &'static str)>,
) -> Result<()> {
    let [x, y, z] = origin;
    for ([dx, dy, dz], name) in parts.into_iter().chain([([0, 0, 0], core)]) {
        scene.put(at(x + dx, y + dy, z + dz), name)?;
    }
    Ok(())
}

pub(crate) fn voyage(scene: &mut Scene<'_>) -> Result<()> {
    assemble(scene, [0, 1, -7], CONSOLE, capsule::layout())?;
    scene.put(at(1, 1, -7), "chest")?;
    // 样子：露头上立一台钻机，另一边是发射台。本土的它们不产东西。
    assemble(scene, [-8, 1, -8], "base:outcrop_tungsten", drill_layout())?;
    assemble(scene, [8, 1, -8], CARGO_CONSOLE, port_layout())?;
    Ok(())
}
