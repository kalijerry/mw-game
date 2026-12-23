//! 自动注谐：正前方一排析谐炉、注谐台、机械臂和箱子，后面是线缆和发电机，进场就在做共振晶。

use crate::hosted::{at, settle};
use anyhow::Result;
use mw_network::authority::Scene;

/// 这一排离出生点几格。
const Z: i32 = -6;

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    // 一座析谐炉一次只烧一种料，两种谐质要两座：一座在注谐台左边，一座在它上面。
    scene.put(at(-1, 1, Z), "essence_furnace")?;
    scene.put(at(0, 1, Z), "infusion_table_t1")?;
    scene.put(at(0, 2, Z), "essence_furnace")?;
    scene.put(at(1, 1, Z), "infusion_arm_t2")?;
    // 第二台空臂，拿预设卡把配方套过去。
    scene.put(at(4, 1, Z), "infusion_arm_t2")?;
    scene.put(at(2, 1, Z), "chest")?;
    for x in -2..=1 {
        scene.put(at(x, 1, Z - 1), "cable")?;
    }
    scene.put(at(0, 2, Z - 1), "cable")?;
    scene.put(at(-2, 1, Z - 2), "generator")?;
    settle(scene, 10)?;
    let generator = at(-2, 1, Z - 2);
    scene.fuel(generator, "coal", 16)?;
    for (slot, (name, n)) in [("quartz", 16), ("glass", 32)].into_iter().enumerate() {
        scene.fill(at(2, 1, Z), slot, name, n)?;
    }
    scene.feed(at(-1, 1, Z), "log", 8)?;
    scene.feed(at(0, 2, Z), "iron_ingot", 8)?;
    // 让机械臂停在第一种配方上。
    let arm = at(1, 1, Z);
    scene.press(arm, "arm_next")?;
    settle(scene, 10)?;
    Ok(())
}
