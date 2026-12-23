//! 区域种植：秸秆炉经线缆供电，装置把周围的耕地种满；旁边箱子里放着种子。

use crate::scenes::{at, id, stand};
use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_showcase::ctx::{put, settle};

/// 装置所在的行。
const Z: i32 = -10;

fn place(game: &mut VoxelGame, x: i32, y: i32, z: i32, name: &str) -> Result<(), String> {
    let block = id(game, name)?;
    put(game, at(x, y, z), block)
}

fn fill(game: &mut VoxelGame, x: i32, z: i32, item: &str) -> Result<(), String> {
    place(game, x, 1, z, "chest")?;
    let chest = game.chest_at(at(x, 1, z)).ok_or("这一格不是箱子")?;
    let item = game.items().id(item).ok_or("没有这个物品")?;
    let mut chest = chest.write().map_err(|_| "箱子锁坏了".to_owned())?;
    chest.set_slot(0, Some(ItemStack::new(item, 64)));
    Ok(())
}

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    // 耕地在装置下面一层的周围。
    for x in -4..=4 {
        for z in -4..=4 {
            place(game, x, 0, Z + z, "farmland")?;
        }
    }
    place(game, 0, 0, Z, "stone")?;
    place(game, 0, 1, Z, "area_planter")?;
    fill(game, 1, Z, "seed_wheat")?;
    place(game, 0, 1, Z - 1, "cable")?;
    place(game, 0, 1, Z - 2, "chaff_burner")?;
    fill(game, 1, Z - 2, "straw")?;
    settle(game, 60);
    stand(game, 0, 0)
}
