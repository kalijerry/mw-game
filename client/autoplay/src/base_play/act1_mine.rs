//! 第一幕：基础生存工具、下矿直达 `y=14` 采掘 `ore_deep_crystal` 与 `rift_stone`、合成深晶装备与引燃器。

use super::common::{eat_if_hurt, find_loaded_blocks, safe_tidy};
use super::mine_nav::{climb_one, is_near_lava, poke_sides, tunnel_one_step};
pub(crate) use super::mine_nav::{descend_stair, step_into};
use crate::bot::{Bot, Stuck};
use mw_world::{BlockPos, BlockRegistry, Coord};

/// 准备基础生存工具与两把铁镐（防深层矿坑断镐）。
pub(crate) fn basic_tools(bot: &mut Bot) -> Result<(), Stuck> {
    let steps: &[(&str, u32)] = &[
        ("workbench", 1),
        ("wooden_pick", 1),
        ("wooden_axe", 1),
        ("stone_pick", 1),
        ("bed", 1),
        ("furnace", 1),
        ("torch", 8),
        ("copper_ingot", 3),
        ("copper_pick", 1),
        ("iron_ingot", 7),
        ("iron_pick", 2),
        ("iron_axe", 1),
    ];
    for &(item, count) in steps {
        if bot.late() {
            return Err(format!("超过时限：还没做出 {item}"));
        }
        bot.get(item, count)?;
        safe_tidy(bot);
    }
    Ok(())
}

/// 下到深岩层采掘 `ore_deep_crystal`，凑够深晶镐、深晶剑以及后续门器/密钥所需的 `deep_crystal`。
pub(crate) fn mine_deep_crystal_and_gear(bot: &mut Bot) -> Result<(), Stuck> {
    const TARGET_Y: Coord = 17;
    let mut heading = 0usize;
    let (mut steps, mut fails, mut last_dc) = (0u32, 0u32, bot.have("deep_crystal"));
    loop {
        // 至少 10 颗深晶：深晶镐(3) + 深晶剑(2) + 裂隙引燃器(1) + 4×圣所信标钥(4)。
        let need_more = if bot.have("crystal_pick") > 0 { 0 } else { 3 }
            + if bot.have("crystal_sword") > 0 { 0 } else { 2 }
            + if bot.have("rift_igniter") > 0 { 0 } else { 1 }
            + 4u32.saturating_sub(bot.have("sanctum_key"));
        let cur_dc = bot.have("deep_crystal");
        if cur_dc > last_dc {
            eprintln!("    [主线采掘] deep_crystal={cur_dc}/{need_more}");
            last_dc = cur_dc;
        }
        if cur_dc >= need_more {
            break;
        }
        if bot.late() {
            return Err(format!(
                "超过时限：还差 {} 颗 deep_crystal",
                need_more - cur_dc
            ));
        }
        safe_tidy(bot);
        eat_if_hurt(bot);
        if bot.have("iron_pick") == 0 && bot.have("crystal_pick") == 0 {
            let _ = bot.get("iron_pick", 1);
        }
        if bot.cell().y > TARGET_Y + 6 {
            descend_stair(bot, TARGET_Y)?;
            continue;
        }
        if bot.have("crystal_pick") == 0 && cur_dc >= 3 {
            let _ = bot.get("crystal_pick", 1);
            last_dc = bot.have("deep_crystal");
            continue;
        }
        if mine_visible_nearby(bot, "base:ore_deep_crystal", "deep_crystal", 10) {
            fails = 0;
            continue;
        }
        if bot.have("crystal_pick") == 0 && bot.have("iron_pick") == 0 {
            return Err("没有 3 级及以上镐可挖深晶矿".into());
        }
        if steps > 0 && steps % 4 == 0 {
            poke_sides(bot, heading);
            if mine_visible_nearby(bot, "base:ore_deep_crystal", "deep_crystal", 10) {
                continue;
            }
        }
        if tunnel_one_step(bot, &mut heading) {
            steps += 1;
            fails = 0;
        } else {
            heading = (heading + 1) % 4;
            fails += 1;
            if fails.is_multiple_of(8) {
                let _ = climb_one(bot);
            }
            if fails > 80 {
                return Err("深层巷道四周受阻，无法继续掘进".into());
            }
        }
        if steps > 1200 {
            return Err("深层巷道挖掘 1200 步仍未凑够 deep_crystal".into());
        }
    }

    if bot.have("crystal_pick") == 0 {
        bot.get("crystal_pick", 1)?;
    }
    if bot.have("crystal_sword") == 0 {
        bot.get("crystal_sword", 1)?;
    }
    // 随身多备些木板/木棍，避免回地表补料。
    if bot.have("stick") < 4 {
        let _ = bot.get("stick", 4);
    }
    Ok(())
}

/// 在 `y=17` 附近用深晶镐采集至少 12 块 `rift_stone`，并合成 `rift_igniter`。
pub(crate) fn mine_rift_and_igniter(bot: &mut Bot) -> Result<(), Stuck> {
    if bot.have("crystal_pick") == 0 {
        return Err("缺少 crystal_pick，无法开采 rift_stone".into());
    }
    const TARGET_Y: Coord = 17;
    let mut heading = 1usize;
    let (mut steps, mut fails) = (0u32, 0u32);
    while bot.have("rift_stone") < 12 {
        if bot.late() {
            return Err(format!(
                "超过时限：还差 {} 块 rift_stone",
                12u32.saturating_sub(bot.have("rift_stone"))
            ));
        }
        if bot.have("crystal_pick") == 0 {
            return Err("采掘裂隙岩途中丢失 crystal_pick".into());
        }
        safe_tidy(bot);
        eat_if_hurt(bot);
        if bot.cell().y > TARGET_Y + 6 {
            descend_stair(bot, TARGET_Y)?;
            continue;
        }
        if mine_visible_nearby(bot, "base:rift_stone", "rift_stone", 10) {
            fails = 0;
            continue;
        }
        if steps > 0 && steps % 4 == 0 {
            poke_sides(bot, heading);
            if mine_visible_nearby(bot, "base:rift_stone", "rift_stone", 10) {
                continue;
            }
        }
        if tunnel_one_step(bot, &mut heading) {
            steps += 1;
            fails = 0;
        } else {
            heading = (heading + 1) % 4;
            fails += 1;
            if fails.is_multiple_of(8) {
                let _ = climb_one(bot);
            }
            if fails > 80 {
                return Err("裂隙岩采掘四周受阻，无法继续掘进".into());
            }
        }
        if steps > 1200 {
            return Err("深层巷道挖掘 1200 步仍未凑够 rift_stone".into());
        }
    }
    if bot.have("rift_igniter") == 0 {
        if bot.have("deep_crystal") == 0 {
            mine_deep_crystal_and_gear(bot)?;
        }
        bot.get("rift_igniter", 1)?;
    }
    Ok(())
}

/// 在当前已加载且邻近可挖的 `block_name` 中挖取一块并拾取掉落。
/// 仅选取至少有一面暴露在空气中的方块，严格遵守玩家视线规则。
fn mine_visible_nearby(bot: &mut Bot, block_name: &str, item_key: &str, radius: Coord) -> bool {
    let me = bot.cell();
    let is_rift = item_key == "rift_stone";
    let min_y = if is_rift { 14 } else { 15 };
    let list = find_loaded_blocks(bot, block_name, me, radius, (me.y - 4).max(1), me.y + 4);
    for at in list {
        if at.y < min_y || !has_exposed_face(bot, at) || (!is_rift && is_near_lava(bot, at)) {
            continue;
        }
        let had = bot.have(item_key);
        if bot.reach(at).and_then(|()| bot.break_cell(at)).is_ok() {
            if super::common::solid_block_under(bot, at.offset([0, -1, 0]))
                && !super::common::is_lava(bot, at.offset([0, -1, 0]))
            {
                bot.pick_up(item_key, had);
            }
            let now = bot.have(item_key);
            if now > had {
                eprintln!(
                    "    [主线采掘] +{now} ({item_key}) 于 {},{},{}",
                    at.x, at.y, at.z
                );
            }
            return true;
        }
    }
    false
}

fn has_exposed_face(bot: &Bot, at: BlockPos) -> bool {
    crate::sense::SIDES.into_iter().any(|d| {
        bot.game
            .block(at.offset(d))
            .and_then(|id| bot.game.registry().def(id))
            .is_some_and(|def| !def.solid && !def.liquid)
    })
}
