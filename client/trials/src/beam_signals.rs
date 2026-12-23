//! 光束信号：探测器看着光束里有没有电流过来点灯；拉杆让转台换一边供电。

use crate::scenes::{at, id, stand};
use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_showcase::ctx::{put, settle};

/// 光路所在的行。
const Z: i32 = -8;

fn place(game: &mut VoxelGame, x: i32, z: i32, name: &str) -> Result<(), String> {
    let block = id(game, name)?;
    put(game, at(x, 1, z), block)
}

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    place(game, -6, Z, "chaff_burner")?;
    place(game, -6, Z + 1, "chest")?;
    let chest = game.chest_at(at(-6, 1, Z + 1)).ok_or("这一格不是箱子")?;
    {
        let straw = game.items().id("straw").ok_or("没有物品 straw")?;
        let mut chest = chest.write().map_err(|_| "箱子锁坏了".to_owned())?;
        chest.set_slot(0, Some(ItemStack::new(straw, 64)));
    }
    place(game, -5, Z, "beam_relay")?;
    place(game, -2, Z, "beam_detector")?;
    place(game, -2, Z + 1, "signal_wire")?;
    place(game, -2, Z + 2, "signal_lamp")?;
    // 转台放下时朝东，拉一下拉杆转向南。
    place(game, 2, Z, "beam_turntable")?;
    place(game, 2, Z - 1, "lever")?;
    place(game, 5, Z, "beam_relay")?;
    place(game, 6, Z, "cable")?;
    place(game, 7, Z, "essence_furnace")?;
    place(game, 2, Z + 4, "beam_relay")?;
    stand(game, 7, Z + 3)?;
    crate::infusion::feed(game, at(7, 1, Z), "log", 32)?;
    settle(game, 60);
    stand(game, 0, 0)
}
