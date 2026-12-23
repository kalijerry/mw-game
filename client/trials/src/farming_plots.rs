//! 只靠摆方块的农场场景：后期作物的水渠与棚子、蜂场。

use crate::hosted::{at, fill, settle};
use anyhow::Result;
use mw_network::authority::Scene;

/// 后期作物：几畦引了水的地，一角盖着顶给喜暗的菇类。
pub(crate) fn late(scene: &mut Scene<'_>) -> Result<()> {
    for z in [-4, -11, -18] {
        fill(scene, -8..=8, 0..=0, z..=z, "water")?;
    }
    // 右手边的棚顶，底下暗处种荧光菇和菇。
    fill(scene, 4..=8, 4..=4, -3..=-1, "stone")?;
    Ok(())
}

/// 蜂场：面前一排五种野蜂巢，身后一座木蜂箱。
pub(crate) fn bees(scene: &mut Scene<'_>) -> Result<()> {
    for (i, kind) in ["field", "shade", "frost", "marsh", "deep"]
        .iter()
        .enumerate()
    {
        let x = i as i32 * 2 - 4;
        let hive = &format!("wild_hive_{kind}");
        fill(scene, x..=x, 1..=1, -3..=-3, hive)?;
    }
    // 木蜂箱旁放一个堆肥箱：页面上能看到它被认作催变方块。
    fill(scene, 2..=2, 1..=1, 3..=3, "composter")?;
    scene.put(at(0, 1, 3), "apiary_wood")?;
    settle(scene, 10)?;
    Ok(())
}
