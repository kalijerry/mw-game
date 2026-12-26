//! 第四幕：进入 `base:void_sanctum`、敲碎 4 根 `base:sanctum_crystal` 破盾、击败 `base:sanctum_warden`、确认 `sanctum_trophy` 并走入 `base:return_portal` 通关。

use super::bridge::{bridge_toward, walk_into_portal};
use super::common::{
    eat_if_hurt, equip_best_weapon, find_loaded_blocks, hold_bridge_block, in_dim, nearest_actor,
    refresh_mainline, reset_sense_after_dim_switch, wait_mainline,
};
use crate::bot::{Bot, Stuck};
use crate::path::mid;
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 踏入 `base:sanctum_portal` 进入终境虚空圣所并等待首领与 4 根晶柱同步。
pub(crate) fn enter_void_sanctum(bot: &mut Bot) -> Result<(), Stuck> {
    if !in_dim(bot, "void_sanctum") {
        let mut portals = find_loaded_blocks(bot, "base:sanctum_portal", bot.cell(), 16, 20, 28);
        if portals.is_empty() {
            super::act3_sanctum::travel_and_light_pedestals(bot)?;
            portals = find_loaded_blocks(bot, "base:sanctum_portal", bot.cell(), 16, 20, 28);
        }
        let portal = portals
            .into_iter()
            .next()
            .ok_or("找不到已开启的 base:sanctum_portal")?;
        walk_into_portal(bot, portal, "void_sanctum")?;
    }
    reset_sense_after_dim_switch(bot);
    if !wait_mainline(bot, 20, |h| h.boss_active && h.boss_max_hp == 200) {
        return Err("进入 void_sanctum 后未同步到活跃界核守卫".into());
    }
    Ok(())
}

/// 沿竞技场外围安全靠近 4 座晶柱，垫脚升至够高处依次敲碎全部 `base:sanctum_crystal`。
pub(crate) fn break_all_crystals(bot: &mut Bot) -> Result<(), Stuck> {
    let mut attempts = 0u32;
    while bot.mainline_view().crystals_alive > 0 {
        if bot.late() {
            return Err(format!(
                "破除晶柱超时，仍剩 {}",
                bot.mainline_view().crystals_alive
            ));
        }
        if !in_dim(bot, "void_sanctum") {
            enter_void_sanctum(bot)?;
        }
        eat_if_hurt(bot);
        let crystals = find_loaded_blocks(
            bot,
            "base:sanctum_crystal",
            BlockPos::new(0, 68, 0),
            24,
            65,
            72,
        );
        let Some(crystal) = crystals.first().copied() else {
            refresh_mainline(bot, 15);
            attempts += 1;
            if attempts > 8 {
                return Err("在 void_sanctum 找不到晶柱但 HUD 仍显示护盾存活".into());
            }
            continue;
        };
        // 站到柱脚外侧 2 格（远离中心首领且避开不可破坏的晶柱底座）。
        let stand = if crystal.x.abs() >= crystal.z.abs() {
            crystal.offset([(crystal.x.signum() * 2) as i32, -3, 0])
        } else {
            crystal.offset([0, -3, (crystal.z.signum() * 2) as i32])
        };
        let reach = move |_: &Bot, p: BlockPos| {
            let d = mid(p) - mid(stand);
            d.x.hypot(d.z) <= 1.6
        };
        if bot.go(mid(stand), &reach).is_err() {
            let _ = bridge_toward(bot, mid(stand), 65, 32);
        }
        // 晶柱高 y=68，若从地面视线被柱顶遮挡则垫 1 格（eyes=67.62）。
        if bot.sight_on(crystal).is_none() || bot.feet().distance(mid(crystal)) > 4.2 {
            let _ = super::mine_nav::climb_one(bot);
            let _ = hold_bridge_block(bot);
        }
        if let Err(e) = bot.break_cell(crystal) {
            eprintln!("    [破晶柱] 尝试敲 {:?} 失败：{e}", crystal);
            let _ = super::mine_nav::climb_one(bot);
            let _ = bot.break_cell(crystal);
        }
        refresh_mainline(bot, 15);
        attempts += 1;
        if attempts > 16 {
            return Err("敲碎晶柱尝试超过 16 次".into());
        }
    }
    Ok(())
}

/// 装备深晶剑与界核守卫周旋直至击败，并核实掉落/发放的 `sanctum_trophy`。
pub(crate) fn defeat_warden(bot: &mut Bot) -> Result<(), Stuck> {
    if bot.mainline_view().crystals_alive > 0 {
        break_all_crystals(bot)?;
    }
    equip_best_weapon(bot);
    eprintln!(
        "    [界核守卫] 进场 csword={} berry={} slot={:?} held={:?}",
        bot.have("crystal_sword"),
        bot.have("berry"),
        bot.slot_of("crystal_sword"),
        bot.inv.held().map(|s| bot.items.get(s.item).key.clone())
    );
    let prev = bot.in_fight;
    bot.in_fight = true;
    let mut rounds = 0u32;
    let mut retreat = true;
    let mut safe_ticks = 0u32;
    let mut last_hp = bot.health;
    let mut last_boss = bot.mainline_view().boss_hp;
    let mut last_held = bot.inv.held().map(|s| bot.items.get(s.item).key.clone());
    while bot.mainline_view().boss_active {
        if bot.late() {
            bot.in_fight = prev;
            return Err(format!(
                "击败界核守卫超时，剩余 HP={}/{}",
                bot.mainline_view().boss_hp,
                bot.mainline_view().boss_max_hp
            ));
        }
        if !in_dim(bot, "void_sanctum") {
            eprintln!(
                "    [界核守卫] 离开虚空圣所 r={rounds} dim={} hp={} boss={}",
                bot.game.active_dimension_slug(),
                bot.health,
                bot.mainline_view().boss_hp
            );
            bot.in_fight = prev;
            enter_void_sanctum(bot)?;
            bot.in_fight = true;
            equip_best_weapon(bot);
            retreat = true;
            safe_ticks = 0;
        }
        let Some((pos, height, dist)) = nearest_actor(bot, "base:sanctum_warden") else {
            refresh_mainline(bot, 10);
            continue;
        };
        let has_food = ["berry", "cooked_meat", "bread", "apple"]
            .into_iter()
            .any(|k| bot.slot_of(k).is_some());
        if bot.health < 18 && has_food && dist >= 6.2 {
            eat_if_hurt(bot);
            equip_best_weapon(bot);
        }
        if retreat {
            if dist < 6.3 {
                let aim = pos + Vec3::Y * (height * 0.5);
                let md = bot.turn_to(aim).0;
                let mut inp = FrameInput {
                    mouse_delta: md,
                    ..FrameInput::default()
                };
                inp.movement.forward = -1.0;
                inp.movement.sprint = true;
                bot.tick(inp);
                safe_ticks = 0;
            } else {
                refresh_mainline(bot, 2);
                equip_best_weapon(bot);
                safe_ticks += 1;
                let need_heal = bot.health <= 11 && safe_ticks < 40;
                if safe_ticks >= 6 && !need_heal {
                    retreat = false;
                    safe_ticks = 0;
                }
            }
        } else if dist > 5.48 {
            let reach = move |_: &Bot, p: BlockPos| mid(p).distance(pos) <= 6.2;
            if dist > 7.5 {
                let _ = bot.go(pos, &reach);
            } else {
                let aim = pos + Vec3::Y * (height * 0.5);
                let mut inp = FrameInput {
                    mouse_delta: bot.turn_to(aim).0,
                    ..FrameInput::default()
                };
                inp.movement.forward = 1.0;
                inp.movement.sprint = true;
                bot.tick(inp);
            }
        } else {
            let aim = pos + Vec3::Y * (height * 0.5);
            let (md, aimed) = bot.turn_to(aim);
            let mut inp = FrameInput {
                mouse_delta: md,
                attack_held: aimed,
                ..FrameInput::default()
            };
            inp.movement.forward = -1.0;
            bot.tick(inp);
            retreat = true;
            safe_ticks = 0;
        }
        rounds += 1;
        let cur_held = bot.inv.held().map(|s| bot.items.get(s.item).key.clone());
        let cur_boss = bot.mainline_view().boss_hp;
        if rounds <= 160
            && (cur_held != last_held || bot.health != last_hp || cur_boss != last_boss)
        {
            eprintln!(
                "    [界核守卫] Δ r={rounds} dist={dist:.2} hp={last_hp}->{} boss={last_boss}->{cur_boss} held={last_held:?}->{cur_held:?} csword={}",
                bot.health,
                bot.have("crystal_sword")
            );
            last_hp = bot.health;
            last_boss = cur_boss;
            last_held = cur_held;
        }
        if rounds.is_multiple_of(120) {
            let held = bot.inv.held().map(|s| bot.items.get(s.item).key.clone());
            eprintln!(
                "    [界核守卫] r={rounds} dist={dist:.2} hp={} boss={}/{} held={held:?}",
                bot.health,
                bot.mainline_view().boss_hp,
                bot.mainline_view().boss_max_hp
            );
        }
        if rounds > 1800 {
            bot.in_fight = prev;
            return Err("与界核守卫交战超过 1800 拍仍未分胜负".into());
        }
    }
    bot.in_fight = prev;
    bot.await_server();
    refresh_mainline(bot, 15);
    if bot.have("sanctum_trophy") == 0 {
        return Err("击败界核守卫后背包中未收到 sanctum_trophy".into());
    }
    Ok(())
}

/// 踏入中央 3×3 `base:return_portal` 安全返回主世界，并确认权威端 `victory == true`。
pub(crate) fn return_and_confirm_victory(bot: &mut Bot) -> Result<(), Stuck> {
    if in_dim(bot, "void_sanctum") {
        let portals = find_loaded_blocks(
            bot,
            "base:return_portal",
            BlockPos::new(0, 64, 0),
            12,
            62,
            66,
        );
        let portal = portals
            .into_iter()
            .next()
            .ok_or("击败首领后在竞技场找不到 base:return_portal")?;
        let reach = move |_: &Bot, p: BlockPos| mid(p).distance(mid(portal)) <= 2.5;
        if bot.go(mid(portal), &reach).is_err() {
            bridge_toward(bot, mid(portal), 65, 40)?;
        }
        walk_into_portal(bot, portal, "overworld")?;
        reset_sense_after_dim_switch(bot);
    }
    if !wait_mainline(bot, 30, |h| h.victory) {
        return Err("返回主世界后权威端仍未置位 victory == true".into());
    }
    if bot.have("sanctum_trophy") == 0 {
        return Err("通关结算时缺失 sanctum_trophy".into());
    }
    Ok(())
}
