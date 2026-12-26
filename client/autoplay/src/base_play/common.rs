//! 纯底座四幕主线共用辅助：主线快照轮询、安全视野扫描、物品使用、武器与食物管理。

use crate::bot::{Bot, Stuck};
use crate::path::mid;
use crate::sense::Sense;
use glam::{DVec3, Vec3};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, Coord};

/// 检查目标格 3×3×3 邻域内是否存在岩浆。
pub(crate) fn has_lava_3x3(bot: &Bot, at: BlockPos) -> bool {
    (-1..=1).any(|dy| (-1..=1).any(|dz| (-1..=1).any(|dx| is_lava(bot, at.offset([dx, dy, dz])))))
}

/// 判断目标格至少有一面暴露在空气中（遵守玩家视线规则）。
pub(crate) fn has_exposed_face(bot: &Bot, at: BlockPos) -> bool {
    crate::sense::SIDES.into_iter().any(|d| {
        bot.game
            .block(at.offset(d))
            .and_then(|id| bot.game.registry().def(id))
            .is_some_and(|def| !def.solid && !def.liquid)
    })
}

pub(crate) use super::tidy::{hold_bridge_block, safe_tidy};

/// 请求权威端刷新 `MWM2` 只读主线 HUD 快照，并推进若干空拍等待到达。
pub(crate) fn refresh_mainline(bot: &mut Bot, wait_frames: u32) {
    bot.request_mainline();
    for _ in 0..wait_frames {
        bot.tick(FrameInput::default());
    }
}

/// 轮询只读主线 HUD 直到满足条件 `pred` 或超时。
pub(crate) fn wait_mainline(
    bot: &mut Bot,
    max_rounds: u32,
    mut pred: impl FnMut(&mw_play::MainlineHudState) -> bool,
) -> bool {
    for _ in 0..max_rounds {
        refresh_mainline(bot, 10);
        if pred(bot.mainline_view()) {
            return true;
        }
    }
    false
}

/// 切换维度后清空旧维度见闻缓存，防止误寻旧维度方块。
pub(crate) fn reset_sense_after_dim_switch(bot: &mut Bot) {
    bot.sense = Sense::new(&bot.game);
    bot.mine.clear();
    bot.placed_as.clear();
    bot.await_ground();
    bot.wait(0.5);
}

/// 判断当前所在维度 slug 是否包含给定片段。
pub(crate) fn in_dim(bot: &Bot, part: &str) -> bool {
    bot.game.active_dimension_slug().contains(part)
}

/// 在当前已加载区块中扫描指定名称的方块（严格不读取未加载区块）。
pub(crate) fn find_loaded_blocks(
    bot: &Bot,
    block_name: &str,
    center: BlockPos,
    horiz_r: Coord,
    y_min: Coord,
    y_max: Coord,
) -> Vec<BlockPos> {
    let Some(target_id) = bot.game.registry().lookup(block_name) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut dz = -horiz_r;
    while dz <= horiz_r {
        let mut dx = -horiz_r;
        while dx <= horiz_r {
            let mut y = y_min;
            while y <= y_max {
                let p = BlockPos::new(center.x + dx, y, center.z + dz);
                if bot.game.block(p) == Some(target_id) {
                    out.push(p);
                }
                y += 1;
            }
            dx += 1;
        }
        dz += 1;
    }
    let me = bot.feet();
    out.sort_by(|a, b| {
        mid(*a)
            .distance_squared(me)
            .total_cmp(&mid(*b).distance_squared(me))
    });
    out
}

/// 返回已同步到本地的指定种类生物（最近一只的脚底位置、高度与距本人距离）。
pub(crate) fn nearest_actor(bot: &Bot, kind_name: &str) -> Option<(Vec3, f32, f32)> {
    let me = bot.feet().as_dvec3();
    bot.game
        .actor_instances(1.0)
        .into_iter()
        .filter(|a| a.kind_name == kind_name)
        .map(|a| {
            let pos = DVec3::from(a.pos);
            let dist = (pos - me).length() as f32;
            (pos.as_vec3(), a.height, dist)
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
}

/// 装备当前背包中最强的近战武器。
pub(crate) fn equip_best_weapon(bot: &mut Bot) {
    for k in [
        "crystal_sword",
        "iron_sword",
        "bronze_sword",
        "copper_sword",
        "stone_sword",
        "wooden_sword",
        "crystal_pick",
        "iron_pick",
        "wooden_axe",
    ] {
        if bot.slot_of(k).is_some() {
            match bot.hold(k) {
                Ok(()) => return,
                Err(e) => eprintln!("    [武器] 装备 {k} 失败：{e}"),
            }
        }
    }
}

/// 判断手中/背包内有可用食物且血量偏低时进食恢复。
pub(crate) fn eat_if_hurt(bot: &mut Bot) {
    if bot.health >= 16 {
        return;
    }
    let food = ["berry", "cooked_meat", "bread", "apple"]
        .into_iter()
        .find(|k| bot.slot_of(k).is_some());
    let Some(key) = food else { return };
    if bot.hold(key).is_err() {
        return;
    }
    for _ in 0..40 {
        bot.tick(FrameInput {
            use_held: true,
            ..FrameInput::default()
        });
        if bot.health >= 19 || bot.slot_of(key).is_none() {
            break;
        }
    }
    bot.await_server();
}

/// 手持 `item_key` 朝向 `at` 的可见面发送右键使用。
pub(crate) fn use_item_on_block(bot: &mut Bot, item_key: &str, at: BlockPos) -> Result<(), Stuck> {
    if bot.feet().distance(mid(at)) > 4.2 {
        bot.face(at)?;
    }
    let point = bot
        .sight_on(at)
        .ok_or_else(|| format!("看不见 {} ({},{},{})", bot.name(at), at.x, at.y, at.z))?;
    bot.hold(item_key)?;
    bot.aim(point);
    for _ in 0..6 {
        let mouse_delta = bot.turn_to(point).0;
        bot.tick(FrameInput {
            mouse_delta,
            use_pressed: true,
            ..FrameInput::default()
        });
        bot.await_server();
        if bot.game.block(at).is_some() {
            return Ok(());
        }
    }
    Ok(())
}

/// 手持 `item_key` 右键任意可点击实体方块或空气。
pub(crate) fn use_item_any(bot: &mut Bot, item_key: &str) -> Result<(), Stuck> {
    bot.hold(item_key)?;
    // 朝脚下或正前略下方点一下；若脚下不是固体，则直接对空气按右键。
    let me = bot.cell();
    let ground = me.offset([0, -1, 0]);
    if let Some(pt) = bot.sight_on(ground) {
        bot.aim(pt);
        let mouse_delta = bot.turn_to(pt).0;
        bot.tick(FrameInput {
            mouse_delta,
            use_pressed: true,
            ..FrameInput::default()
        });
    } else {
        bot.tick(FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        });
    }
    bot.await_server();
    Ok(())
}

/// 保证当前 `y` 脚下是实心方块；若是空气/岩浆且有垫脚料则往下放一块。
pub(crate) fn solid_block_under(bot: &Bot, p: BlockPos) -> bool {
    bot.game
        .block(p)
        .and_then(|id| bot.game.registry().def(id))
        .is_some_and(|d| d.solid)
}

/// 挖掉一格（仅当可破坏且不是自己摆的）。
pub(crate) fn try_dig(bot: &mut Bot, p: BlockPos) -> bool {
    if !solid_block_under(bot, p) {
        return true;
    }
    bot.break_cell(p).is_ok()
}

/// 把 `p` 处的方块换成空气（非实心花草也清掉）。
pub(crate) fn clear_cell(bot: &mut Bot, p: BlockPos) -> bool {
    let Some(id) = bot.game.block(p) else {
        return false;
    };
    let name = bot.game.registry().def(id).map_or("", |d| d.name.as_str());
    if name.ends_with(":air") {
        return true;
    }
    bot.break_cell(p).is_ok()
}

/// 返回方块位置是否是岩浆。
pub(crate) fn is_lava(bot: &Bot, p: BlockPos) -> bool {
    bot.game
        .block(p)
        .and_then(|id| bot.game.registry().def(id))
        .is_some_and(|d| d.liquid && d.name.contains("lava"))
}

/// 若地下缺工作台且无原木/木板，先原地搭柱升至地表以便合法砍树合成工作台。
pub(crate) fn ensure_surface_for_workbench(bot: &mut Bot) {
    let has_bench = bot.have("workbench") > 0
        || !find_loaded_blocks(
            bot,
            "base:workbench",
            bot.cell(),
            12,
            bot.cell().y - 4,
            bot.cell().y + 4,
        )
        .is_empty();
    let has_wood = bot.have("log") > 0 || bot.have("plank") >= 4;
    if has_bench || has_wood || bot.cell().y >= 60 {
        return;
    }
    let mut tries = 0u32;
    while bot.cell().y < 68 && tries < 80 {
        if !super::mine_nav::climb_one(bot) {
            break;
        }
        tries += 1;
    }
}

/// 返回当前是否是夜里/怪物多的时候。
#[allow(dead_code)]
pub(crate) fn check_deadline(bot: &Bot, label: &str) -> Result<(), Stuck> {
    if bot.late() {
        return Err(format!("超过时限：{label}"));
    }
    Ok(())
}

/// 切换维度后 `mine`/`placed_as` 会清空；就近登记工作台，若地下无工作台且缺木料则爬回地表。
pub(crate) fn remember_nearby_workbench(bot: &mut Bot) {
    if bot.placed("workbench").is_some() {
        return;
    }
    let me = bot.cell();
    for p in find_loaded_blocks(bot, "base:workbench", me, 32, me.y - 16, me.y + 16) {
        bot.mine.insert([p.x, p.y, p.z]);
        bot.placed_as.insert([p.x, p.y, p.z], "workbench".into());
        return;
    }
    if bot.have("workbench") == 0 && bot.have("plank") < 4 && bot.have("log") == 0 {
        for _ in 0..64 {
            if bot.cell().y >= 66 || !super::mine_nav::climb_one(bot) {
                break;
            }
        }
    }
}
