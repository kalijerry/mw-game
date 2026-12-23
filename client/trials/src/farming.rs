//! 种地的场景：几畦引了水的地，背包里带锄头、堆肥和十三种种子。

use crate::scenes::{fill, stand};
use mw_play::VoxelGame;

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    // 三条水渠，两边各四格内都浇得到。
    for z in [-4, -11, -18] {
        fill(game, -8..=8, 0..=0, z..=z, "water")?;
    }
    // 几丛野浆果。
    for x in [3, 5, 7] {
        fill(game, x..=x, 1..=1, -2..=-2, "wild_berry_bush")?;
    }
    // 另一边是野生纤维草和两截能刮树脂的原木。
    for x in [-7, -5, -3] {
        fill(game, x..=x, 1..=1, -2..=-2, "wild_fiber_grass")?;
    }
    fill(game, -9..=-9, 1..=2, -2..=-2, "log_resin")?;
    // 先饿一截，带的饭菜马上能吃。
    game.work_up_hunger();
    stand(game, 0, 0)
}

/// 后期作物：几畦引了水的地，一角盖着顶给喜暗的菇类。
pub(crate) fn late(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    for z in [-4, -11, -18] {
        fill(game, -8..=8, 0..=0, z..=z, "water")?;
    }
    // 右手边的棚顶，底下暗处种荧光菇和菇。
    fill(game, 4..=8, 4..=4, -3..=-1, "stone")?;
    stand(game, 0, 0)
}

/// 厨房：面前一座装好了四样炊具的灶台。
pub(crate) fn kitchen(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    crate::infusion::place(game, 0, -2, "stove_hub")?;
    mw_showcase::ctx::settle(game, 10);
    for ware in ["board", "clay_pot", "pan", "earth_oven"] {
        let stove = crate::scenes::at(0, 1, -2);
        crate::infusion::feed(game, stove, &format!("cookware_{ware}"), 1)?;
    }
    game.work_up_hunger();
    stand(game, 0, 0)
}

/// 蜂场：面前一排五种野蜂巢，身后一座木蜂箱。
pub(crate) fn bees(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    for (i, kind) in ["field", "shade", "frost", "marsh", "deep"]
        .iter()
        .enumerate()
    {
        let x = i as i32 * 2 - 4;
        let hive = &format!("wild_hive_{kind}");
        fill(game, x..=x, 1..=1, -3..=-3, hive)?;
    }
    // 木蜂箱旁放一个堆肥箱：页面上能看到它被认作催变方块。
    fill(game, 2..=2, 1..=1, 3..=3, "composter")?;
    crate::infusion::place(game, 0, 3, "apiary_wood")?;
    mw_showcase::ctx::settle(game, 10);
    stand(game, 0, 0)
}
