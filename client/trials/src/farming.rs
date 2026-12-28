//! 种地的场景：几畦引了水的地、厨房和蜂场。

use crate::hosted::{at, fill, settle};
use anyhow::Result;
use mw_network::authority::Scene;

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    // 三条水渠，两边各四格内都浇得到。
    for z in [-4, -11, -18] {
        fill(scene, -8..=8, 0..=0, z..=z, "water")?;
    }
    // 几丛野浆果。
    for x in [3, 5, 7] {
        fill(scene, x..=x, 1..=1, -2..=-2, "wild_berry_bush")?;
    }
    // 另一边是野生纤维草和两截能刮树脂的原木。
    for x in [-7, -5, -3] {
        fill(scene, x..=x, 1..=1, -2..=-2, "wild_fiber_grass")?;
    }
    fill(scene, -9..=-9, 1..=2, -2..=-2, "log_resin")?;
    Ok(())
}

/// 厨房：面前一座装好了四样炊具的灶台。
pub(crate) fn kitchen(scene: &mut Scene<'_>) -> Result<()> {
    scene.put(at(0, 1, -2), "stove_hub")?;
    settle(scene, 10)?;
    for ware in ["board", "clay_pot", "pan", "earth_oven"] {
        let stove = at(0, 1, -2);
        scene.feed(stove, &format!("cookware_{ware}"), 1)?;
    }
    Ok(())
}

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

/// 基因工业：终端和八台部件挤在一起，两侧各一个野蜂巢供取样。
pub(crate) fn genes(scene: &mut Scene<'_>) -> Result<()> {
    for (x, z, block) in [
        (0, -3, "gene_bank_t2"),
        (-1, -3, "mutagen_chamber_t4"),
        (1, -3, "template_writer_t4"),
        (0, -4, "growth_vat_t5"),
        (-2, -3, "sampler_t2"),
        (-1, -4, "injector_t2"),
        (2, -3, "acclimator_t3"),
        (1, -4, "incubator_t2"),
        (0, -5, "culture_vat_t3"),
    ] {
        scene.put(at(x, 1, z), block)?;
    }
    for (x, kind) in [(-4, "field"), (4, "shade")] {
        let hive = &format!("wild_hive_{kind}");
        fill(scene, x..=x, 1..=1, -3..=-3, hive)?;
    }
    settle(scene, 10)?;
    Ok(())
}
