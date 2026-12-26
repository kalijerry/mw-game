//! 第三幕：合成 `sanctum_locator` 与 4 把 `sanctum_key`，按定位器提示方位前往终境圣所，沿南侧螺旋竖井下行并点亮 4 座门座。

use super::common::{
    eat_if_hurt, find_loaded_blocks, refresh_mainline, safe_tidy, solid_block_under, use_item_any,
    use_item_on_block, wait_mainline,
};
use crate::bot::{Bot, Stuck};
use crate::path::mid;
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};

/// 合成 `sanctum_locator` 与 4 把 `sanctum_key`，使用定位器获取圣所方向提示。
pub(crate) fn craft_and_locate_sanctum(bot: &mut Bot) -> Result<(), Stuck> {
    safe_tidy(bot);
    for k in ["cinder_shard", "rift_dust", "deep_crystal"] {
        if bot.have(k) > 0 {
            bot.book.mark_stocked(&bot.items, k);
        }
    }
    if bot.have("sanctum_locator") == 0 {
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
        if hint.contains("已抵达")
            || !find_loaded_blocks(bot, "base:sanctum_pedestal", bot.cell(), 32, 20, 32).is_empty()
            || !find_loaded_blocks(bot, "base:sanctum_brick", bot.cell(), 24, 56, 96).is_empty()
        {
            break;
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
        let peds = find_loaded_blocks(bot, "base:sanctum_pedestal", bot.cell(), 16, 20, 28);
        let Some(ped) = peds.first().copied() else {
            descend_sanctum_shaft(bot)?;
            rounds += 1;
            if rounds > 6 {
                return Err("在圣所密室内找不到未点亮的门座".into());
            }
            continue;
        };
        let stand = ped.offset([0, 1, 0]);
        march_chamber_to(bot, stand, 3.0)?;
        use_item_on_block(bot, "sanctum_key", ped)?;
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

fn descend_sanctum_shaft(bot: &mut Bot) -> Result<(), Stuck> {
    // 找已载入的高处 sanctum_brick（井口在地面之上），并走进中央竖井。
    let top_bricks = find_loaded_blocks(bot, "base:sanctum_brick", bot.cell(), 28, 35, 110);
    if top_bricks.is_empty() {
        return Err("附近已载入区块未找到终境圣所入口竖井".into());
    }
    let min_x = top_bricks.iter().map(|p| p.x).min().unwrap_or(0);
    let max_x = top_bricks.iter().map(|p| p.x).max().unwrap_or(0);
    let max_z = top_bricks.iter().map(|p| p.z).max().unwrap_or(0);
    let rim_y = top_bricks.iter().map(|p| p.y).max().unwrap_or(70);
    let shaft_center = BlockPos::new((min_x + max_x) / 2, rim_y, max_z - 2);
    // 先抵达竖井南口外侧并走上阶梯环。
    let mouth = shaft_center.offset([0, 0, 2]);
    let reach_mouth =
        move |_: &Bot, p: BlockPos| (p.x - mouth.x).abs() <= 2 && (p.z - mouth.z).abs() <= 2;
    let _ = bot.go(mid(mouth), &reach_mouth);
    // 顺着 8 格螺旋阶梯一格一格安全下行至 y=25（避免直接坠井摔死）。
    const RING: [(Coord, Coord); 8] = [
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
    ];
    let mut stuck_count = 0u32;
    while bot.cell().y > 26 {
        if bot.late() {
            return Err("沿圣所螺旋竖井下行超时".into());
        }
        let me = bot.cell();
        let next_step = RING
            .iter()
            .filter_map(|&(rx, rz)| {
                let c = BlockPos::new(shaft_center.x + rx, me.y - 1, shaft_center.z + rz);
                let floor = c.offset([0, -1, 0]);
                (solid_block_under(bot, floor) && !solid_block_under(bot, c)).then_some(c)
            })
            .min_by_key(|c| (c.x - me.x).abs() + (c.z - me.z).abs());
        if let Some(next) = next_step {
            super::act1_mine::step_into(bot, next);
            stuck_count = 0;
        } else {
            // 兜底：若找不到相邻下行阶梯，则向竖井中心靠一步后继续。
            let fall = BlockPos::new(shaft_center.x, me.y - 1, shaft_center.z);
            super::act1_mine::step_into(bot, fall);
            stuck_count += 1;
            if stuck_count > 60 {
                return Err("无法继续沿着圣所螺旋阶梯下行".into());
            }
        }
    }
    // 从竖井底部出口（-Z 方向）步入密室。
    let doorway = BlockPos::new(shaft_center.x, 25, shaft_center.z - 3);
    let _ = bot.go(mid(doorway), &move |_, p| p.z <= doorway.z);
    Ok(())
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

fn march_chamber_to(bot: &mut Bot, target: BlockPos, dist: f32) -> Result<(), Stuck> {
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
        assert_eq!(parse_compass_dir("北 · 312格"), Some((0.0, -1.0)));
        assert_eq!(parse_compass_dir("东北 · 280格"), Some((0.7071, -0.7071)));
        assert_eq!(parse_compass_dir("东 · 300格"), Some((1.0, 0.0)));
        assert_eq!(parse_compass_dir("东南 · 400格"), Some((0.7071, 0.7071)));
        assert_eq!(parse_compass_dir("南 · 256格"), Some((0.0, 1.0)));
        assert_eq!(parse_compass_dir("西南 · 320格"), Some((-0.7071, 0.7071)));
        assert_eq!(parse_compass_dir("西 · 333格"), Some((-1.0, 0.0)));
        assert_eq!(parse_compass_dir("西北 · 512格"), Some((-0.7071, -0.7071)));
        assert_eq!(parse_compass_dir("已抵达圣所"), None);
    }
}
