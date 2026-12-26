//! 纯底座跨维度搭桥与传送门步入辅助（绝不调用传送或改世界命令）。

use super::common::{clear_cell, hold_bridge_block, in_dim, solid_block_under};
use crate::bot::{Bot, Stuck};
use crate::path::mid;
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};

/// 连续无进展的步数上限（防止卡在墙角、空隙或岩浆边缘无限重试）。
pub(crate) const MAX_STALL_STEPS: u32 = 4;

/// 判断当前距目标的水平距离是否相对历史最佳距离有实质缩短。
pub(crate) fn made_horiz_progress(best_dist: f32, cur_dist: f32) -> bool {
    cur_dist + 0.25 < best_dist
}

/// 更新水平进展跟踪：返回 `(new_best, new_stall_steps, stalled)`。
pub(crate) fn advance_bridge_progress(
    best_dist: f32,
    cur_dist: f32,
    stall_steps: u32,
    max_stall: u32,
) -> (f32, u32, bool) {
    if made_horiz_progress(best_dist, cur_dist) {
        (cur_dist, 0, false)
    } else {
        let next_stall = stall_steps.saturating_add(1);
        (best_dist, next_stall, next_stall >= max_stall)
    }
}

/// 沿安全高度 `bridge_y` 朝 `goal` 逐格搭桥或行走，最多走 `max_steps` 格。
pub(crate) fn bridge_toward(
    bot: &mut Bot,
    goal: Vec3,
    bridge_y: Coord,
    max_steps: u32,
) -> Result<(), Stuck> {
    let start_dim = bot.game.active_dimension_slug().to_owned();
    let start = bot.cell();
    let mut best_dist = (goal.x - (start.x as f32 + 0.5)).hypot(goal.z - (start.z as f32 + 0.5));
    let mut stall_steps = 0u32;
    let mut last_y = start.y;
    for _ in 0..max_steps {
        if bot.late() {
            let me = bot.cell();
            return Err(format!(
                "搭桥超过时限（目标 {:.1},{:.1},{:.1}，当前 {},{},{}）",
                goal.x, goal.y, goal.z, me.x, me.y, me.z
            ));
        }
        if bot.game.active_dimension_slug() != start_dim {
            return Ok(());
        }
        if bot.health < 14 && bot.have("berry") > 0 {
            super::common::eat_if_hurt(bot);
        }
        let me = bot.cell();
        let dx = goal.x - (me.x as f32 + 0.5);
        let dz = goal.z - (me.z as f32 + 0.5);
        if dx.hypot(dz) < 2.2 {
            return Ok(());
        }
        let step_dir = if dx.abs() >= dz.abs() {
            [if dx > 0.0 { 1 } else { -1 }, 0]
        } else {
            [0, if dz > 0.0 { 1 } else { -1 }]
        };
        if me.y < bridge_y {
            let climbed = me.y > last_y;
            last_y = me.y;
            if climbed {
                stall_steps = 0;
            } else {
                stall_steps = stall_steps.saturating_add(1);
                if stall_steps >= MAX_STALL_STEPS {
                    return Err(format!(
                        "搭桥爬升无进展（y={}/{bridge_y}，连续 {stall_steps} 步）",
                        me.y
                    ));
                }
            }
            super::mine_nav::climb_one(bot);
            continue;
        }
        last_y = me.y;
        let next = me.offset([step_dir[0], 0, step_dir[1]]);
        let floor = next.offset([0, -1, 0]);
        clear_cell(bot, next.offset([0, 1, 0]));
        clear_cell(bot, next);
        if !solid_block_under(bot, floor) {
            place_bridge_floor(bot, me.offset([0, -1, 0]), step_dir, &start_dim)?;
        }
        if bot.game.active_dimension_slug() != start_dim {
            return Ok(());
        }
        walk_one_safe(bot, next);
        if bot.game.active_dimension_slug() != start_dim {
            return Ok(());
        }
        let after = bot.cell();
        let after_dist = (goal.x - (after.x as f32 + 0.5)).hypot(goal.z - (after.z as f32 + 0.5));
        let (next_best, next_stall, stalled) =
            advance_bridge_progress(best_dist, after_dist, stall_steps, MAX_STALL_STEPS);
        best_dist = next_best;
        stall_steps = next_stall;
        if stalled {
            return Err(format!(
                "搭桥无水平进展（距目标 {after_dist:.1} 格，连续 {stall_steps} 步）"
            ));
        }
    }
    Ok(())
}

fn place_bridge_floor(
    bot: &mut Bot,
    support: BlockPos,
    dir: [i32; 2],
    start_dim: &str,
) -> Result<(), Stuck> {
    if bot.late() {
        return Err("放置桥面超过时限".into());
    }
    if bot.game.active_dimension_slug() != start_dim {
        return Ok(());
    }
    let target = support.offset([dir[0], 0, dir[1]]);
    if solid_block_under(bot, target) {
        return Ok(());
    }
    let _key = hold_bridge_block(bot)?;
    let dir_v = Vec3::new(dir[0] as f32, 0.0, dir[1] as f32);
    let face_pt = mid(support) + dir_v * 0.48;
    // 先移到 `support` 朝 `target` 的外缘并潜行防坠（视角回头瞄向 `support` 外侧面）。
    for _ in 0..24 {
        if bot.late() {
            return Err("放置桥面超过时限".into());
        }
        if bot.game.active_dimension_slug() != start_dim {
            return Ok(());
        }
        let past = (bot.feet() - mid(support)).dot(dir_v);
        if past >= 0.65 {
            break;
        }
        let edge_pt = mid(support) + dir_v * 1.2;
        let mut inp = FrameInput {
            mouse_delta: bot.turn_to(edge_pt.with_y(bot.eye().y)).0,
            ..FrameInput::default()
        };
        inp.movement.forward = 1.0;
        inp.movement.sneak = true;
        bot.tick(inp);
    }
    for _ in 0..16 {
        if bot.late() {
            return Err("放置桥面超过时限".into());
        }
        if bot.game.active_dimension_slug() != start_dim {
            return Ok(());
        }
        let (md, aimed) = bot.turn_to(face_pt);
        let past = (bot.feet() - mid(support)).dot(dir_v);
        let mut inp = FrameInput {
            mouse_delta: md,
            use_pressed: aimed && past > 0.50,
            ..FrameInput::default()
        };
        inp.movement.forward = if past <= 0.65 { -0.8 } else { 0.0 };
        inp.movement.sneak = true;
        bot.tick(inp);
        if inp.use_pressed {
            bot.await_server();
            if bot.game.active_dimension_slug() != start_dim {
                return Ok(());
            }
            if solid_block_under(bot, target) {
                return Ok(());
            }
        }
    }
    if bot.game.active_dimension_slug() != start_dim {
        return Ok(());
    }
    // 兜底：若 `face_pt` 视角略偏，改用通用放置逻辑（不强行抛错，交由调用方重试）。
    let key = hold_bridge_block(bot)?;
    bot.place_at(&key, target)
}

fn walk_one_safe(bot: &mut Bot, target: BlockPos) {
    let goal = mid(target);
    for _ in 0..18 {
        if bot.late() || bot.cell() == target {
            return;
        }
        let mut inp = FrameInput {
            mouse_delta: bot.turn_to(goal.with_y(bot.eye().y)).0,
            ..FrameInput::default()
        };
        inp.movement.forward = 1.0;
        inp.movement.sneak = true;
        bot.tick(inp);
    }
}

/// 从高架桥上安全挖开脚下临时垫脚石，落回传送门高度。
pub(crate) fn drop_to_portal(bot: &mut Bot, portal: BlockPos, want_dim: &str) {
    for _ in 0..8 {
        if bot.cell().y <= portal.y + 1 || in_dim(bot, want_dim) {
            break;
        }
        let below = bot.cell().offset([0, -1, 0]);
        if !matches!(bot.name(below), "base:cinder_portal" | "base:rift_stone") {
            let _ = clear_cell(bot, below);
        }
        bot.wait(0.2);
    }
}

/// 走入并右键触发传送门方块，直到切换到目标维度 `want_dim`。
pub(crate) fn walk_into_portal(
    bot: &mut Bot,
    portal: BlockPos,
    want_dim: &str,
) -> Result<(), Stuck> {
    let target = mid(portal);
    for i in 0..160u32 {
        if in_dim(bot, want_dim) {
            return Ok(());
        }
        let mouse_delta = bot.turn_to(target).0;
        let dist = bot.feet().distance(target);
        let mut inp = FrameInput {
            mouse_delta,
            use_pressed: dist < 4.5 && i.is_multiple_of(4),
            ..FrameInput::default()
        };
        inp.movement.forward = if dist > 0.3 { 1.0 } else { 0.0 };
        inp.movement.jump = dist > 0.8 && bot.cell().y < portal.y;
        bot.tick(inp);
        if in_dim(bot, want_dim) {
            return Ok(());
        }
    }
    Err(format!("未能通过传送门进入 {want_dim}"))
}

/// 包装 `bridge_toward`：超时立即返回错误；连续无进展达 `MAX_STALL_STEPS` 时报错。
pub(crate) fn step_bridge(
    bot: &mut Bot,
    goal: Vec3,
    bridge_y: Coord,
    steps: u32,
    stalls: &mut u32,
    label: &str,
) -> Result<bool, Stuck> {
    match bridge_toward(bot, goal, bridge_y, steps) {
        Ok(()) => {
            *stalls = 0;
            Ok(true)
        }
        Err(e) if bot.late() || *stalls + 1 >= MAX_STALL_STEPS => Err(e),
        Err(e) => {
            *stalls += 1;
            eprintln!("    [搭桥] {label}无进展（{stalls}/{MAX_STALL_STEPS}）：{e}");
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{advance_bridge_progress, made_horiz_progress, MAX_STALL_STEPS};

    #[test]
    fn horiz_progress_requires_minimum_gain() {
        assert!(made_horiz_progress(10.0, 9.7));
        assert!(!made_horiz_progress(10.0, 9.8));
        assert!(!made_horiz_progress(10.0, 10.5));
    }

    #[test]
    fn bridge_progress_resets_and_stalls_at_cap() {
        let (best, stall, stalled) = advance_bridge_progress(10.0, 9.0, 2, MAX_STALL_STEPS);
        assert_eq!((best, stall, stalled), (9.0, 0, false));
        let mut cur = (best, stall, stalled);
        for step in 1..MAX_STALL_STEPS {
            cur = advance_bridge_progress(cur.0, 9.0, cur.1, MAX_STALL_STEPS);
            assert_eq!(cur, (9.0, step, false));
        }
        cur = advance_bridge_progress(cur.0, 9.0, cur.1, MAX_STALL_STEPS);
        assert_eq!(cur, (9.0, MAX_STALL_STEPS, true));
    }
}
