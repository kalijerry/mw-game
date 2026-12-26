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
        let portals = find_loaded_blocks(bot, "base:sanctum_portal", bot.cell(), 16, 20, 28);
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
        // 站到柱脚外侧（尽量远离中心首领）。
        let stand = if crystal.x.abs() >= crystal.z.abs() {
            crystal.offset([crystal.x.signum() as i32, -3, 0])
        } else {
            crystal.offset([0, -3, crystal.z.signum() as i32])
        };
        bridge_toward(bot, mid(stand), 65, 40)?;
        // 晶柱高 y=68，站在 y=65 时距离眼睛 y=66.62 约 2.1m，直接抬头敲碎（若太高再垫 1 格）。
        if bot.feet().distance(mid(crystal)) > 4.2 {
            let _ = hold_bridge_block(bot);
            let mut inp = FrameInput::default();
            inp.movement.jump = true;
            bot.tick(inp);
        }
        bot.break_cell(crystal)?;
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
    let prev = bot.in_fight;
    bot.in_fight = true;
    equip_best_weapon(bot);
    let mut rounds = 0u32;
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
            bot.in_fight = prev;
            enter_void_sanctum(bot)?;
            bot.in_fight = true;
            equip_best_weapon(bot);
        }
        let Some((pos, height, dist)) = nearest_actor(bot, "base:sanctum_warden") else {
            refresh_mainline(bot, 10);
            continue;
        };
        if bot.health < 10 {
            // 暂退到 7 格以外吃食物回血再进场。
            let away = (bot.feet() - pos).with_y(0.0).normalize_or(Vec3::Z);
            let safe = pos + away * 7.5;
            let md = bot.turn_to(safe.with_y(bot.eye().y)).0;
            let mut inp = FrameInput {
                mouse_delta: md,
                ..FrameInput::default()
            };
            inp.movement.forward = 1.0;
            bot.tick(inp);
            eat_if_hurt(bot);
            equip_best_weapon(bot);
        } else {
            let aim = pos + Vec3::Y * (height * 0.5);
            let md = bot.turn_to(aim).0;
            let mut inp = FrameInput {
                mouse_delta: md,
                attack_held: dist < 4.8,
                ..FrameInput::default()
            };
            inp.movement.forward = if dist > 4.2 {
                0.8
            } else if dist < 3.4 {
                -0.8
            } else {
                0.0
            };
            bot.tick(inp);
        }
        rounds += 1;
        if rounds.is_multiple_of(12) {
            refresh_mainline(bot, 2);
        }
        if rounds > 1200 {
            bot.in_fight = prev;
            return Err("与界核守卫交战超过 1200 拍仍未分胜负".into());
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
        bridge_toward(bot, mid(portal), 65, 40)?;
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
