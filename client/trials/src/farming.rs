//! 种地的场景：几畦引了水的地，背包里带锄头、堆肥和十三种种子。

use crate::scenes::{fill, stand};
use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame};
use mw_world::BlockPos;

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

/// 厨房：面前一座装好了四样炊具的灶台。
pub(crate) fn kitchen(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    let block = crate::scenes::id(game, "stove_hub")?;
    mw_showcase::ctx::put(game, crate::scenes::at(0, 1, -2), block)?;
    mw_showcase::ctx::settle(game, 10);
    for ware in ["board", "clay_pot", "pan", "earth_oven"] {
        let stove = crate::scenes::at(0, 1, -2);
        feed(game, stove, &format!("cookware_{ware}"), 1)?;
    }
    game.work_up_hunger();
    stand(game, 0, 0)
}

/// 从临时背包里向 `target` 处的设备交料。
fn feed(game: &mut VoxelGame, target: BlockPos, name: &str, n: u32) -> Result<(), String> {
    let (items, _) = mw_play::default_items().map_err(|e| e.to_string())?;
    let item = items.id(name).ok_or_else(|| format!("没有物品 {name}"))?;
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(item, n)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.put_input(&mut s, target, name, n)
}
