//! 蒸汽供电：取水机给砖砌锅炉进水，锅炉的蒸汽带蒸汽机，经线缆供一台粉碎机，余电进蓄电池。进场时炉子已经烧热。

use crate::hosted::{at, settle};
use anyhow::Result;
use mw_network::authority::Scene;

/// 锅炉控制器所在的行；炉身向玩家这边占三格。
const Z: i32 = -12;
/// 控制器的横坐标。
const X: i32 = -6;
/// 粉碎机的横坐标；旁边的蓄电池收余电。
const MILL: i32 = 0;

/// 冷炉 100 秒升到满温，多走一会儿让蒸汽机和蓄电池进入状态。
const WARM_UP_FRAMES: usize = 130 * 60;

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    // 炉身：三个火箱、三个水箱在中间一排。
    for dx in -1..=1 {
        for dz in 0..=2 {
            for y in 1..=2 {
                scene.put(at(X + dx, y, Z + dz), "shell_t1")?;
            }
        }
        scene.put(at(X + dx, 1, Z + 1), "boiler_firebox_t2")?;
        scene.put(at(X + dx, 2, Z + 1), "boiler_water_tank_t2")?;
    }
    scene.put(at(X, 1, Z), "boiler_brick_controller_t2")?;
    scene.put(at(X, 1, Z + 2), "port_item_in")?;
    scene.put(at(X - 1, 2, Z + 2), "port_fluid_in_t1")?;
    scene.put(at(X, 2, Z + 2), "port_fluid_out_t1")?;
    // 趁出汽管还没挡住进料口，先把煤放进去。
    settle(scene, 20)?;
    scene.feed(at(X, 1, Z + 2), "coal", 64)?;
    // 进水：水口西面的管子接到取水机，取水机贴着一格用玻璃围住的水。
    scene.put(at(X - 2, 2, Z + 2), "fluid_pipe_t3")?;
    scene.put(at(X - 2, 1, Z + 2), "fluid_pipe_t3")?;
    for p in [
        [X - 3, 1, Z + 4],
        [X - 4, 1, Z + 3],
        [X - 2, 1, Z + 4],
        [X - 3, 1, Z + 2],
    ] {
        scene.put(at(p[0], p[1], p[2]), "glass")?;
    }
    scene.put(at(X - 3, 1, Z + 3), "water")?;
    scene.put(at(X - 2, 1, Z + 3), "water_pump_t0")?;
    // 出汽：管子向东接到蒸汽机。
    for x in X..=X + 3 {
        scene.put(at(x, 2, Z + 3), "fluid_pipe_t3")?;
    }
    scene.put(at(X + 3, 1, Z + 3), "steam_engine_t1")?;
    for x in X + 4..=MILL + 1 {
        scene.put(at(x, 1, Z + 3), "cable_t1")?;
    }
    scene.put(at(MILL, 1, Z + 4), "crusher")?;
    scene.put(at(MILL + 1, 1, Z + 4), "battery")?;
    settle(scene, 20)?;
    settle(scene, WARM_UP_FRAMES)?;
    // 烧热了再下料，进场时粉碎机才刚开工。
    scene.feed(at(MILL, 1, Z + 4), "copper_ore", 64)?;
    Ok(())
}
