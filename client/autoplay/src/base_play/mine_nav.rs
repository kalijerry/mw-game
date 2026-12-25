//! 第一幕深层下矿阶梯、支洞探矿与水平步进辅助。

use super::common::{clear_cell, eat_if_hurt, is_lava, safe_tidy, solid_block_under, try_dig};
use crate::bot::{Bot, Stuck};
use crate::path::mid;
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};

/// 沿安全阶梯向下挖至目标高度 `target_y`。
pub(crate) fn descend_stair(bot: &mut Bot, target_y: Coord) -> Result<(), Stuck> {
    let mut dir = 0usize;
    let mut attempts = 0u32;
    while bot.cell().y > target_y {
        if bot.late() {
            return Err(format!("下矿阶梯超时，当前 y={}", bot.cell().y));
        }
        safe_tidy(bot);
        eat_if_hurt(bot);
        let [dx, dz] = cardinal(dir);
        let me = bot.cell();
        let next = me.offset([dx, -1, dz]);
        let above = me.offset([dx, 0, dz]);
        let head = me.offset([dx, 1, dz]);
        let hazard = [next, above, head, next.offset([0, -1, 0])]
            .into_iter()
            .any(|p| is_lava(bot, p));
        if hazard {
            dir = (dir + 1) % 4;
            attempts += 1;
            if attempts > 16 {
                return Err("四周皆为岩浆，无法继续下挖".into());
            }
            continue;
        }
        clear_cell(bot, head);
        clear_cell(bot, above);
        clear_cell(bot, next);
        let floor = next.offset([0, -1, 0]);
        if !solid_block_under(bot, floor) {
            if let Ok(brick) = super::common::hold_bridge_block(bot) {
                let _ = bot.place_at(&brick, floor);
            }
            if !solid_block_under(bot, floor) || is_lava(bot, floor) {
                dir = (dir + 1) % 4;
                attempts += 1;
                if attempts.is_multiple_of(2) {
                    let mut h = dir;
                    let _ = tunnel_one_step(bot, &mut h);
                }
                if attempts > 60 {
                    if bot.cell().y <= target_y + 8 {
                        return Ok(());
                    }
                    return Err("阶梯下挖前方悬空，无法继续".into());
                }
                continue;
            }
        }
        if step_into(bot, next) {
            attempts = 0;
        } else {
            dir = (dir + 1) % 4;
            attempts += 1;
            if attempts > 40 {
                return Err("阶梯下挖受阻".into());
            }
        }
    }
    Ok(())
}

/// 在主巷道两侧各掘 3 格 1×2 支洞以合法暴露邻近岩壁（不透视未暴露矿脉）。
pub(crate) fn poke_sides(bot: &mut Bot, heading: usize) {
    let me = bot.cell();
    for side in [(heading + 1) % 4, (heading + 3) % 4] {
        let [dx, dz] = cardinal(side);
        for d in 1..=3 {
            let p = me.offset([dx * d, 0, dz * d]);
            let h = me.offset([dx * d, 1, dz * d]);
            if is_lava(bot, p) || is_lava(bot, h) || is_near_lava(bot, p) {
                break;
            }
            if !try_dig(bot, h) || !try_dig(bot, p) {
                break;
            }
        }
    }
}

/// 判断目标格任一相邻面是否存在岩浆（防止挖穿岩浆湖，同时不因下方深处岩浆误封路径）。
pub(crate) fn is_near_lava(bot: &Bot, at: BlockPos) -> bool {
    crate::sense::SIDES
        .into_iter()
        .any(|d| is_lava(bot, at.offset(d)))
}

/// 沿水平方向 `heading` 掘进一格 1×2 巷道；若前方遇岩浆或无法推进返回 `false`。
pub(crate) fn tunnel_one_step(bot: &mut Bot, heading: &mut usize) -> bool {
    let [dx, dz] = cardinal(*heading);
    let me = bot.cell();
    let front = me.offset([dx, 0, dz]);
    let head = me.offset([dx, 1, dz]);
    let floor = me.offset([dx, -1, dz]);
    if is_lava(bot, front) || is_lava(bot, head) || is_lava(bot, floor) || is_near_lava(bot, front)
    {
        return false;
    }
    if !try_dig(bot, head) || !try_dig(bot, front) {
        return false;
    }
    if !solid_block_under(bot, floor) {
        if bot.place_at("cobble", floor).is_err() || !solid_block_under(bot, floor) {
            return false;
        }
    }
    // 禁止踏入下方紧邻岩浆或未封底的空洞，杜绝从 y=16 坠入 y=13 岩浆池。
    if !solid_block_under(bot, floor) || is_lava(bot, floor) {
        return false;
    }
    step_into(bot, front)
}

/// 优先朝未访问方向掘进一格（防止遇阻后 180° 折返重复走空巷道）。
pub(crate) fn step_tunnel_unvisited(
    bot: &mut Bot,
    heading: &mut usize,
    visited: &mut std::collections::HashSet<(Coord, Coord)>,
) -> bool {
    let me = bot.cell();
    visited.insert((me.x, me.z));
    let order = [
        *heading,
        (*heading + 1) % 4,
        (*heading + 3) % 4,
        (*heading + 2) % 4,
    ];
    for cand in order {
        let [dx, dz] = cardinal(cand);
        if visited.contains(&(me.x + Coord::from(dx), me.z + Coord::from(dz))) {
            continue;
        }
        let mut try_h = cand;
        if tunnel_one_step(bot, &mut try_h) {
            *heading = cand;
            return true;
        }
    }
    tunnel_one_step(bot, heading)
}

/// 平直走入相邻格 `target`（最长 1.5 秒）。
pub(crate) fn step_into(bot: &mut Bot, target: BlockPos) -> bool {
    let goal = mid(target);
    for _ in 0..30 {
        if bot.cell() == target {
            return true;
        }
        let mouse_delta = bot.turn_to(goal.with_y(bot.eye().y)).0;
        let mut input = FrameInput {
            mouse_delta,
            ..FrameInput::default()
        };
        input.movement.forward = 1.0;
        if target.y > bot.cell().y {
            input.movement.jump = true;
        }
        bot.tick(input);
    }
    bot.cell() == target
}

/// 遇坑或岩浆受阻时尝试向上垫一格脱离低洼处。
pub(crate) fn climb_one(bot: &mut Bot) -> bool {
    let me = bot.cell();
    clear_cell(bot, me.offset([0, 2, 0]));
    if is_lava(bot, me.offset([0, 2, 0])) || is_lava(bot, me.offset([0, 1, 0])) {
        return false;
    }
    let Ok(brick) = super::common::hold_bridge_block(bot) else {
        return false;
    };
    let mut inp = FrameInput::default();
    inp.movement.jump = true;
    for _ in 0..10 {
        bot.tick(inp);
        if bot.cell().y > me.y {
            let _ = bot.place_at(&brick, me);
            return bot.cell().y > me.y;
        }
    }
    false
}

/// 四向水平单位向量（`+X`, `+Z`, `-X`, `-Z`）。
pub(crate) fn cardinal(idx: usize) -> [i32; 2] {
    match idx % 4 {
        0 => [1, 0],
        1 => [0, 1],
        2 => [-1, 0],
        _ => [0, -1],
    }
}
