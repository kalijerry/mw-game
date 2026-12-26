//! 第三幕：合成 `sanctum_locator` 与 4 把 `sanctum_key`，按定位器提示方位前往终境圣所，沿南侧螺旋竖井下行并点亮 4 座门座。

use super::act3_shaft::descend_sanctum_shaft;
use super::common::{
    eat_if_hurt, find_loaded_blocks, refresh_mainline, safe_tidy, use_item_any, use_item_on_block,
    wait_mainline,
};
use crate::bot::{Bot, Stuck};
use crate::path::mid;
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 合成 `sanctum_locator` 与 4 把 `sanctum_key`，使用定位器获取圣所方向提示。
pub(crate) fn craft_and_locate_sanctum(bot: &mut Bot) -> Result<(), Stuck> {
    safe_tidy(bot);
    super::common::remember_nearby_workbench(bot);
    for k in ["cinder_shard", "rift_dust", "deep_crystal"] {
        if bot.have(k) > 0 {
            bot.book.mark_stocked(&bot.items, k);
        }
    }
    if bot.have("sanctum_locator") == 0 {
        super::common::ensure_surface_for_workbench(bot);
        bot.get("sanctum_locator", 1)?;
    }
    if bot.have("sanctum_key") < 4 {
        if bot.have("deep_crystal") < 4u32.saturating_sub(bot.have("sanctum_key")) {
            super::act1_mine::mine_deep_crystal_and_gear(bot)?;
        }
        bot.get("sanctum_key", 4)?;
    }
    use_item_any(bot, "sanctum_locator")?;
    if !wait_mainline(bot, 20, |h| !h.sanctum_hint.is_empty()) {
        return Err("使用 sanctum_locator 后未收到 sanctum_hint".into());
    }
    Ok(())
}

/// 沿 `sanctum_hint` 方位前往圣所，从南侧螺旋竖井下行至 `y=24..=32` 密室并点亮全部 4 座门座。
pub(crate) fn travel_and_light_pedestals(bot: &mut Bot) -> Result<(), Stuck> {
    // 0) 若仍在地下（如裂隙门附近），先爬回地表再长途行进，避免坠入岩浆丢装备。
    if bot.cell().y < 55 && !bot.mainline_view().sanctum_hint.contains("已抵达") {
        for _ in 0..64 {
            if bot.cell().y >= 66 || !super::mine_nav::climb_one(bot) {
                break;
            }
        }
    }
    // 在地表长途行进前顺手补足浆果（84 个），供第四幕界核守卫战 20 击全程回血。
    if bot.cell().y >= 55 && bot.have("berry") < 84 && bot.mainline_view().pedestals_lit < 4 {
        let _ = bot.get("berry", 84);
    }
    // 1) 按定位器方位长距离导航直到看见圣所砖。
    let mut marches = 0u32;
    loop {
        if bot.late() {
            return Err("前往终境圣所超时".into());
        }
        eat_if_hurt(bot);
        safe_tidy(bot);
        refresh_mainline(bot, 10);
        let hint = bot.mainline_view().sanctum_hint.clone();
        let near_ped =
            !find_loaded_blocks(bot, "base:sanctum_pedestal", bot.cell(), 32, 20, 32).is_empty();
        let near_brick =
            !find_loaded_blocks(bot, "base:sanctum_brick", bot.cell(), 24, 56, 96).is_empty();
        if hint.contains("已抵达") || near_ped || near_brick {
            break;
        }
        if marches.is_multiple_of(8) && bot.have("sanctum_locator") > 0 {
            let _ = use_item_any(bot, "sanctum_locator");
        }
        let Some((dx, dz)) = parse_compass_dir(&hint) else {
            use_item_any(bot, "sanctum_locator")?;
            marches += 1;
            if marches > 10 {
                return Err(format!("无法解析 sanctum_hint：{hint}"));
            }
            continue;
        };
        let me = bot.feet();
        let goal = Vec3::new(me.x + dx * 28.0, me.y, me.z + dz * 28.0);
        let arrived = move |_: &Bot, p: BlockPos| {
            let d = mid(p) - goal;
            d.x.hypot(d.z) < 4.0
        };
        if bot.go(goal, &arrived).is_err() {
            march_surface_step(bot, goal, 60);
        }
        marches += 1;
        if marches > 60 {
            return Err(format!("长途行进 60 段仍未抵达圣所（最后提示：{hint}）"));
        }
    }

    // 2) 进入南侧螺旋竖井并下行至密室地面 y=25。
    if bot.cell().y > 32 {
        descend_sanctum_shaft(bot)?;
    }

    // 3) 依次点亮 4 座圣所门座。
    let mut rounds = 0u32;
    while bot.mainline_view().pedestals_lit < 4 {
        if bot.late() {
            return Err(format!(
                "点亮门座超时：{}/4",
                bot.mainline_view().pedestals_lit
            ));
        }
        if bot.have("sanctum_key") == 0 {
            return Err(format!(
                "缺少 sanctum_key，无法点亮剩余门座（{}/4）",
                bot.mainline_view().pedestals_lit
            ));
        }
        let peds = find_loaded_blocks(bot, "base:sanctum_pedestal", bot.cell(), 16, 20, 28);
        if peds.is_empty() {
            descend_sanctum_shaft(bot)?;
            rounds += 1;
            if rounds > 6 {
                return Err("在圣所密室内找不到未点亮的门座".into());
            }
            continue;
        }
        let ped = peds[rounds as usize % peds.len()];
        let stand = ped.offset([0, 1, 0]);
        march_chamber_to(bot, stand, 2.2)?;
        if let Err(e) = use_item_on_block(bot, "sanctum_key", ped) {
            eprintln!("    [门座] 点亮 {:?} me={:?} 重试：{e}", ped, bot.cell());
            if e.contains("看不见") && (bot.cell().y > 25 || bot.cell().y < 24) {
                for _ in 0..64 {
                    if bot.cell().y >= 66 || !super::mine_nav::climb_one(bot) {
                        break;
                    }
                }
                let _ = descend_sanctum_shaft(bot);
            }
            let _ = bot.go(mid(stand), &move |_, p| mid(p).distance(mid(stand)) <= 2.2);
            let _ = use_item_on_block(bot, "sanctum_key", ped);
        }
        refresh_mainline(bot, 15);
        rounds += 1;
        if rounds > 20 {
            return Err("尝试点亮门座 20 次仍未集齐 4/4".into());
        }
    }
    if !wait_mainline(bot, 15, |h| h.act >= 4) {
        return Err("四座门座点亮后未进入第四幕".into());
    }
    Ok(())
}

/// 从 `sanctum_hint`（如 `"东北 · 312格"`）提取水平单位方向向量 `(dx, dz)`（`-Z` 北，`+X` 东）。
pub(crate) fn parse_compass_dir(hint: &str) -> Option<(f32, f32)> {
    let dir = hint.split('·').next()?.trim();
    let v = match dir {
        "北" => (0.0, -1.0),
        "东北" => (0.7071, -0.7071),
        "东" => (1.0, 0.0),
        "东南" => (0.7071, 0.7071),
        "南" => (0.0, 1.0),
        "西南" => (-0.7071, 0.7071),
        "西" => (-1.0, 0.0),
        "西北" => (-0.7071, -0.7071),
        _ => return None,
    };
    Some(v)
}

fn march_surface_step(bot: &mut Bot, goal: Vec3, ticks: u32) {
    for _ in 0..ticks {
        let me = bot.feet();
        if (goal.x - me.x).hypot(goal.z - me.z) < 2.5 {
            break;
        }
        let mouse_delta = bot.turn_to(goal.with_y(bot.eye().y)).0;
        let mut inp = FrameInput {
            mouse_delta,
            ..FrameInput::default()
        };
        inp.movement.forward = 1.0;
        inp.movement.jump = true;
        bot.tick(inp);
    }
}

pub(super) fn march_chamber_to(bot: &mut Bot, target: BlockPos, dist: f32) -> Result<(), Stuck> {
    let aim = mid(target);
    for _ in 0..60 {
        if bot.feet().distance(aim) <= dist {
            return Ok(());
        }
        let mouse_delta = bot.turn_to(aim.with_y(bot.eye().y)).0;
        let mut inp = FrameInput {
            mouse_delta,
            ..FrameInput::default()
        };
        inp.movement.forward = 1.0;
        bot.tick(inp);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::parse_compass_dir;

    #[test]
    fn parses_all_eight_compass_hints() {
        let d = 0.7071;
        for (h, e) in [
            ("北 · 312格", Some((0.0, -1.0))),
            ("东北 · 280格", Some((d, -d))),
            ("东 · 300格", Some((1.0, 0.0))),
            ("东南 · 400格", Some((d, d))),
            ("南 · 256格", Some((0.0, 1.0))),
            ("西南 · 320格", Some((-d, d))),
            ("西 · 333格", Some((-1.0, 0.0))),
            ("西北 · 512格", Some((-d, -d))),
            ("已抵达圣所", None),
        ] {
            assert_eq!(parse_compass_dir(h), e, "{h}");
        }
    }
}
