//! 熬釜与药剂：熬釜里已经熬好一锅轻足药剂，背包里另有几瓶药可以直接喝。

use crate::infusion::{feed, place};
use crate::scenes::{at, stand};
use mw_play::VoxelGame;
use mw_showcase::ctx::settle;

/// 熬釜离出生点几格。
const Z: i32 = -3;

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    place(game, 0, Z, "brew_cauldron")?;
    settle(game, 10);
    feed(game, at(0, 1, Z), "brew_base_light", 1)?;
    settle(game, 10);
    Ok(())
}
