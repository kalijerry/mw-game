//! 靶场：三排靶块，近中远各一排，靶上方的灯中箭就亮；右手边的围栏里养着几头牲畜。

use crate::scenes::{at, fill, stand};
use mw_play::{VoxelGame, ANIMAL_DAIRY_KIND, ANIMAL_FOWL_KIND};
use mw_runtime::Residency;
use mw_showcase::ctx::settle;

/// 三排靶离出生点的距离。
const ROWS: [i32; 3] = [8, 16, 28];

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    // 靶道铺水泥，免得高草挡箭。
    fill(game, -5..=5, 0..=0, -31..=1, "concrete")?;
    for (i, far) in ROWS.into_iter().enumerate() {
        // 三排左右错开，远的不被近的挡住。
        let x = (i as i32 - 1) * 4;
        fill(game, x - 1..=x + 1, 1..=1, -far..=-far, "planks")?;
        fill(game, x - 1..=x + 1, 2..=2, -far..=-far, "target_block")?;
        fill(game, x - 1..=x + 1, 3..=3, -far..=-far, "signal_lamp")?;
    }
    // 围栏：石墙两格高，牲畜出不来，隔墙能射到。
    fill(game, 8..=16, 1..=2, -14..=-4, "cobble")?;
    fill(game, 9..=15, 1..=2, -13..=-5, "air")?;
    fill(game, 8..=8, 2..=2, -13..=-5, "air")?;
    for (kind, x, z) in [
        (ANIMAL_DAIRY_KIND, 12, -11),
        (ANIMAL_DAIRY_KIND, 13, -7),
        (ANIMAL_FOWL_KIND, 11, -9),
        (ANIMAL_FOWL_KIND, 14, -9),
    ] {
        let p = at(x, 1, z);
        let feet = [p.x * 1_000 + 500, p.y * 1_000, p.z * 1_000 + 500];
        game.spawn_actor_kind(kind, feet, Some(Residency::Persistent))
            .ok_or_else(|| format!("放不出 {kind}"))?;
    }
    stand(game, 0, 0)?;
    settle(game, 30);
    Ok(())
}
