//! 靶场：三排靶块，近中远各一排，靶上方的灯中箭就亮；右手边的围栏里养着几头牲畜。

use crate::hosted::{at, fill, settle};
use anyhow::Result;
use mw_network::authority::Scene;
use mw_play::{ANIMAL_DAIRY_KIND, ANIMAL_FOWL_KIND};

/// 三排靶离出生点的距离。
const ROWS: [i32; 3] = [8, 16, 28];

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    // 靶道铺水泥，免得高草挡箭。
    fill(scene, -5..=5, 0..=0, -31..=1, "concrete")?;
    for (i, far) in ROWS.into_iter().enumerate() {
        // 三排左右错开，远的不被近的挡住。
        let x = (i as i32 - 1) * 4;
        fill(scene, x - 1..=x + 1, 1..=1, -far..=-far, "planks")?;
        fill(scene, x - 1..=x + 1, 2..=2, -far..=-far, "target_block")?;
        fill(scene, x - 1..=x + 1, 3..=3, -far..=-far, "signal_lamp")?;
    }
    // 围栏：石墙两格高，牲畜出不来，隔墙能射到。
    fill(scene, 8..=16, 1..=2, -14..=-4, "cobble")?;
    fill(scene, 9..=15, 1..=2, -13..=-5, "air")?;
    fill(scene, 8..=8, 2..=2, -13..=-5, "air")?;
    for (kind, x, z) in [
        (ANIMAL_DAIRY_KIND, 12, -11),
        (ANIMAL_DAIRY_KIND, 13, -7),
        (ANIMAL_FOWL_KIND, 11, -9),
        (ANIMAL_FOWL_KIND, 14, -9),
    ] {
        let p = at(x, 1, z);
        let feet = [p[0] * 1_000 + 500, p[1] * 1_000, p[2] * 1_000 + 500];
        scene.summon(kind, feet)?;
    }
    settle(scene, 30)?;
    Ok(())
}
