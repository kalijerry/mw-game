//! 第一幕：基础生存工具、下矿直达 `y=14` 采掘 `ore_deep_crystal` 与 `rift_stone`、合成深晶装备与引燃器。

use super::common::{eat_if_hurt, find_loaded_blocks, safe_tidy};
use super::mine_nav::{
    climb_one, is_near_lava, poke_sides, step_tunnel_unvisited, tunnel_one_step,
};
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
        ("iron_ingot", 6),
        ("iron_pick", 2),
        ("stick", 16),
        ("workbench", 2),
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

/// 在身边空位就地摆工作台补做 `stone_pick` 后回收，绝不长途折返回远处旧工作台（防止误跨岩浆）。
fn craft_local_stone_pick(bot: &mut Bot) {
    if bot.have("stone_pick") > 0
        || bot.have("copper_pick") > 0
        || bot.have("cobble") < 3
        || bot.have("stick") < 2
    {
        return;
    }
    let me = bot.cell();
    let near_wb = find_loaded_blocks(bot, "base:workbench", me, 3, me.y - 1, me.y + 2);
    if !near_wb.is_empty() {
        let _ = bot.get("stone_pick", 1);
        return;
    }
    if bot.have("workbench") == 0 {
        return;
    }
    let mut placed = None;
    for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
        let p = me.offset(d);
        if !super::common::solid_block_under(bot, p)
            && super::common::solid_block_under(bot, p.offset([0, -1, 0]))
            && bot.place_at("workbench", p).is_ok()
        {
            placed = Some(p);
            break;
        }
    }
    if let Some(p) = placed {
        let _ = bot.get("stone_pick", 1);
        let had = bot.have("workbench");
        if bot.break_cell(p).is_ok() {
            bot.pick_up("workbench", had);
        }
    }
}

/// 下到深岩层采掘 `ore_deep_crystal`，凑够深晶镐、深晶剑以及后续门器/密钥所需的 `deep_crystal`。
pub(crate) fn mine_deep_crystal_and_gear(bot: &mut Bot) -> Result<(), Stuck> {
    const TARGET_Y: Coord = 16;
    let mut heading = 0usize;
    let (mut steps, mut fails, mut last_dc) = (0u32, 0u32, bot.have("deep_crystal"));
    let mut visited = std::collections::HashSet::<(Coord, Coord)>::new();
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
        craft_local_stone_pick(bot);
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
        if steps > 0 && steps % 5 == 0 {
            poke_sides(bot, heading);
            if mine_visible_nearby(bot, "base:ore_deep_crystal", "deep_crystal", 10) {
                continue;
            }
        }
        if step_tunnel_unvisited(bot, &mut heading, &mut visited) {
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
    const TARGET_Y: Coord = 15;
    let mut heading = 1usize;
    let (mut steps, mut fails) = (0u32, 0u32);
    let mut visited = std::collections::HashSet::<(Coord, Coord)>::new();
    while bot.have("rift_stone") < 12 {
        if bot.late() {
            return Err(format!(
                "超过时限：还差 {} 块 rift_stone",
                12u32.saturating_sub(bot.have("rift_stone"))
            ));
        }
        if bot.have("crystal_pick") == 0 {
            if bot.have("deep_crystal") >= 3 && bot.get("crystal_pick", 1).is_ok() {
                continue;
            }
            return Err("采掘裂隙岩途中丢失 crystal_pick".into());
        }
        craft_local_stone_pick(bot);
        safe_tidy(bot);
        eat_if_hurt(bot);
        if bot.cell().y > TARGET_Y + 2 {
            descend_stair(bot, TARGET_Y)?;
            continue;
        }
        if bot.cell().y < 15 {
            if climb_one(bot) {
                fails = 0;
                continue;
            }
            if bot.cell().y < 12 {
                let _ = tunnel_one_step(bot, &mut heading);
                heading = (heading + 1) % 4;
                fails += 1;
                if fails > 40 {
                    return Err(format!("坠入低层 y={} 且无法脱困", bot.cell().y));
                }
                continue;
            }
        }
        if mine_visible_nearby(bot, "base:rift_stone", "rift_stone", 8) {
            fails = 0;
            continue;
        }
        if steps > 0 && steps % 3 == 0 {
            poke_sides(bot, heading);
            if mine_visible_nearby(bot, "base:rift_stone", "rift_stone", 8) {
                continue;
            }
        }
        if step_tunnel_unvisited(bot, &mut heading, &mut visited) {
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
    let min_y = if is_rift { 14 } else { 2 };
    let list = find_loaded_blocks(bot, block_name, me, radius, (me.y - 6).max(min_y), me.y + 6);
    for at in list {
        if at.y < min_y || !has_exposed_face(bot, at) {
            continue;
        }
        let near_lava = is_near_lava(bot, at);
        if !is_rift && near_lava {
            continue;
        }
        let had = bot.have(item_key);
        let broke = if near_lava {
            // 岩浆湖岸的裂隙石：仅在当前站位伸手可及范围内直挖，绝不自动寻路靠近岩浆边缘。
            if bot.feet().distance(crate::path::mid(at)) > 4.6 {
                continue;
            }
            bot.break_cell(at)
        } else {
            bot.reach(at).and_then(|()| bot.break_cell(at))
        };
        if broke.is_ok() {
            if !near_lava
                && super::common::solid_block_under(bot, at.offset([0, -1, 0]))
                && !super::common::is_lava(bot, at.offset([0, -1, 0]))
            {
                bot.pick_up(item_key, had);
            } else {
                // 等待掉落飞到脚边或原地捡起，绝不跨进岩浆格。
                bot.await_server();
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
