//! 谐导棒：两座析谐炉贴着充谐台出刚和流，手里的材料够做修补和催长两种棒头。旁边的空箱子给搬运棒头试，
//! 组装机用板和控制板装端帽。

use crate::hosted::{at, settle};
use anyhow::{Context, Result};
use mw_network::authority::Scene;
use mw_world::BlockPos;

/// 这一排离出生点几格。
const Z: i32 = -4;

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    scene.put(at(0, 1, Z), "essence_charger")?;
    for x in [-1, 1] {
        scene.put(at(x, 1, Z), "essence_furnace")?;
    }
    let assembler = at(2, 1, Z);
    scene.put(assembler, "assembler")?;
    for x in -2..=2 {
        scene.put(at(x, 1, Z - 1), "cable")?;
    }
    scene.put(at(-2, 1, Z - 2), "generator")?;
    // 组装机另配一座发电机，析谐炉那一台带不动它。
    scene.put(at(2, 1, Z - 2), "generator")?;
    scene.put(at(3, 1, Z), "chest")?;
    settle(scene, 10)?;
    // 装配机需先选定配方才开工，布景时预选一级端帽方便进场即试。
    let pos = BlockPos::new(assembler[0], assembler[1], assembler[2]);
    let ind = &mut scene.factory()?.industry;
    let out = ind.items().id("wand_cap_t1").context("缺少端帽物品")?.0;
    let recipe = ind
        .shop
        .recipes_at(pos)
        .into_iter()
        .find(|r| r.outputs.first().is_some_and(|&(i, _)| i == out))
        .context("装配机没有端帽配方")?
        .id;
    ind.set_machine_recipe(pos, Some(recipe))
        .map_err(anyhow::Error::msg)?;
    for pos in [at(-2, 1, Z - 2), at(2, 1, Z - 2)] {
        scene.fuel(pos, "coal", 16)?;
    }
    for (x, name) in [(-1, "log"), (1, "iron_ingot")] {
        scene.feed(at(x, 1, Z), name, 8)?;
    }
    settle(scene, 10)?;
    Ok(())
}
