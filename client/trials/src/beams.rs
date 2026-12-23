//! 光束传能：左边秸秆炉贴着第一座中继，隔八格射到第二座，再接线缆给析谐炉供电。

use crate::scenes::{at, id, stand};
use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_showcase::ctx::{put, settle};

/// 光路所在的行。
const Z: i32 = -7;

fn place(game: &mut VoxelGame, x: i32, z: i32, name: &str) -> Result<(), String> {
    let block = id(game, name)?;
    put(game, at(x, 1, z), block)
}

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    place(game, -5, Z, "chaff_burner")?;
    place(game, -5, Z + 1, "chest")?;
    let chest = game.chest_at(at(-5, 1, Z + 1)).ok_or("这一格不是箱子")?;
    {
        let straw = game.items().id("straw").ok_or("没有物品 straw")?;
        let mut chest = chest.write().map_err(|_| "箱子锁坏了".to_owned())?;
        chest.set_slot(0, Some(ItemStack::new(straw, 64)));
    }
    // 中继放下时朝东，正好对着第二座。
    place(game, -4, Z, "beam_relay")?;
    place(game, 4, Z, "beam_relay")?;
    place(game, 5, Z, "cable")?;
    place(game, 6, Z, "essence_furnace")?;
    stand(game, 6, Z + 3)?;
    crate::infusion::feed(game, at(6, 1, Z), "log", 32)?;
    settle(game, 60);
    stand(game, 0, 0)
}
