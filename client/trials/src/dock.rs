//! 载具场景里的站台：卡车侧面有对接口，往前开到站台边停下，两边就换货，站台还给车加水。

use crate::scenes::{at, fill, id};
use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_showcase::ctx::{goto, put, settle};

/// 卡车停在哪，图纸的中线。
pub(crate) const TRUCK: [i32; 2] = [18, -14];
/// 站台在卡车前方多远。
const AHEAD: i32 = 30;
/// 每个发货口先放几组。
const STACKS: usize = 4;
/// 站台的供液口里先装多少毫升水。
const WATER: u32 = 16_000;

/// 摆一个对接口，发货口里先装上 `goods`。
fn port(game: &mut VoxelGame, at: [i32; 3], name: &str, goods: Option<&str>) -> Result<(), String> {
    let block = id(game, name)?;
    let at = self::at(at[0], at[1], at[2]);
    put(game, at, block)?;
    let chest = game.chest_at(at).ok_or("这一格不是对接口")?;
    let Some(key) = goods else {
        return Ok(());
    };
    let item = game
        .items()
        .id(key)
        .ok_or_else(|| format!("没有物品 {key}"))?;
    let mut chest = chest.write().map_err(|_| "箱子锁坏了".to_owned())?;
    for slot in 0..STACKS {
        chest.set_slot(slot, Some(ItemStack::new(item, 64)));
    }
    Ok(())
}

/// 摆一个流体对接口，先装上 `water` 毫升水。
fn spout(game: &mut VoxelGame, at: [i32; 3], name: &str, water: u32) -> Result<(), String> {
    let block = id(game, name)?;
    let at = self::at(at[0], at[1], at[2]);
    put(game, at, block)?;
    let shop = &game.industry().ok_or("没有工厂")?.shop;
    let fluid = shop.fluid_id("water").ok_or("没有水")?;
    let tank = game.tank_at(at).ok_or("这一格不是流体对接口")?;
    let mut tank = tank.write().map_err(|_| "储罐锁坏了".to_owned())?;
    tank.fill(fluid, water).map_err(|e| format!("{e:?}"))?;
    Ok(())
}

/// 给停好的卡车装上对接口，再在前方搭站台。
pub(crate) fn station(game: &mut VoxelGame) -> Result<(), String> {
    let [x, z] = TRUCK;
    // 车斗外侧，比车轮不多伸出来，倒车和贴墙都不碍事。
    goto(game, at(x, 6, z))?;
    port(game, [x + 3, 3, z + 1], "dock_out:east", Some("cobble"))?;
    port(game, [x + 3, 3, z], "dock_in:east", None)?;
    spout(game, [x + 3, 3, z + 2], "dock_fluid_in:east", 0)?;
    settle(game, 5);

    let (wall, stop) = (x + 5, z - AHEAD);
    goto(game, at(x, 6, stop))?;
    fill(game, wall..=wall, 1..=2, stop - 2..=stop + 3, "cobble")?;
    fill(
        game,
        wall + 1..=wall + 1,
        1..=3,
        stop - 2..=stop + 3,
        "cobble",
    )?;
    port(game, [wall, 3, stop + 1], "dock_in:west", None)?;
    port(game, [wall, 3, stop], "dock_out:west", Some("coal"))?;
    spout(game, [wall, 3, stop + 2], "dock_fluid_out:west", WATER)?;
    settle(game, 5);
    Ok(())
}
