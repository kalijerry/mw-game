//! 载具场景里的站台：卡车侧面有对接口，往前开到站台边停下，两边就换货，站台还给车加水。

use crate::hosted::{at, fill, settle};
use anyhow::Result;
use mw_network::authority::Scene;

/// 卡车停在哪，图纸的中线。
pub(crate) const TRUCK: [i32; 2] = [18, -14];
/// 站台在卡车前方多远。
const AHEAD: i32 = 30;
/// 每个发货口先放几组。
const STACKS: usize = 4;
/// 站台的供液口里先装多少毫升水。
const WATER: u32 = 16_000;

/// 摆一个对接口，发货口里先装上 `goods`。
fn port(scene: &mut Scene<'_>, [x, y, z]: [i32; 3], name: &str, goods: Option<&str>) -> Result<()> {
    scene.put(at(x, y, z), name)?;
    if let Some(item) = goods {
        for slot in 0..STACKS {
            scene.fill(at(x, y, z), slot, item, 64)?;
        }
    }
    Ok(())
}

/// 给停好的卡车装上对接口，再在前方搭站台。
pub(crate) fn station(scene: &mut Scene<'_>) -> Result<()> {
    let [x, z] = TRUCK;
    // 车斗外侧，比车轮不多伸出来，倒车和贴墙都不碍事。
    port(scene, [x + 3, 3, z + 1], "dock_out:east", Some("cobble"))?;
    port(scene, [x + 3, 3, z], "dock_in:east", None)?;
    scene.put(at(x + 3, 3, z + 2), "dock_fluid_in:east")?;
    settle(scene, 5)?;

    let (wall, stop) = (x + 5, z - AHEAD);
    fill(scene, wall..=wall, 1..=2, stop - 2..=stop + 3, "cobble")?;
    fill(
        scene,
        wall + 1..=wall + 1,
        1..=3,
        stop - 2..=stop + 3,
        "cobble",
    )?;
    port(scene, [wall, 3, stop + 1], "dock_in:west", None)?;
    port(scene, [wall, 3, stop], "dock_out:west", Some("coal"))?;
    scene.put(at(wall, 3, stop + 2), "dock_fluid_out:west")?;
    scene.pour(at(wall, 3, stop + 2), "water", WATER)?;
    settle(scene, 5)
}
