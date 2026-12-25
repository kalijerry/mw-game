//! 纯底座跨维度搭桥与传送门步入辅助（绝不调用传送或改世界命令）。

use super::common::{clear_cell, hold_bridge_block, in_dim, solid_block_under};
use crate::bot::{Bot, Stuck};
use crate::path::mid;
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};

/// 沿安全高度 `bridge_y` 朝 `goal` 逐格搭桥或行走，最多走 `max_steps` 格。
pub(crate) fn bridge_toward(
    bot: &mut Bot,
    goal: Vec3,
    bridge_y: Coord,
    max_steps: u32,
) -> Result<(), Stuck> {
    for _ in 0..max_steps {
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
            pillar_up_one(bot)?;
            continue;
        }
        let next = me.offset([step_dir[0], 0, step_dir[1]]);
        let floor = next.offset([0, -1, 0]);
        clear_cell(bot, next.offset([0, 1, 0]));
        clear_cell(bot, next);
        if !solid_block_under(bot, floor) {
            place_bridge_floor(bot, me.offset([0, -1, 0]), step_dir)?;
        }
        walk_one_safe(bot, next);
    }
    Ok(())
}

fn pillar_up_one(bot: &mut Bot) -> Result<(), Stuck> {
    let me = bot.cell();
    clear_cell(bot, me.offset([0, 2, 0]));
    hold_bridge_block(bot)?;
    let aim = mid(me.offset([0, -1, 0])) + Vec3::Y * 0.45;
    bot.aim(aim);
    let mouse_delta = bot.turn_to(aim).0;
    let mut input = FrameInput {
        mouse_delta,
        use_pressed: true,
        ..FrameInput::default()
    };
    input.movement.jump = true;
    for _ in 0..8 {
        bot.tick(input);
        input.use_pressed = true;
        if bot.cell().y > me.y {
            break;
        }
    }
    bot.await_server();
    Ok(())
}

fn place_bridge_floor(bot: &mut Bot, support: BlockPos, dir: [i32; 2]) -> Result<(), Stuck> {
    let target = support.offset([dir[0], 0, dir[1]]);
    let key = hold_bridge_block(bot)?;
    let face_pt = mid(support) + Vec3::new(dir[0] as f32 * 0.48, 0.05, dir[1] as f32 * 0.48);
    // 潜行移至边缘，再对支撑块侧面右键搭出下一块地板。
    for _ in 0..6 {
        let mut inp = FrameInput {
            mouse_delta: bot.turn_to(face_pt).0,
            use_pressed: true,
            ..FrameInput::default()
        };
        inp.movement.sneak = true;
        bot.tick(inp);
        bot.await_server();
        if solid_block_under(bot, target) {
            return Ok(());
        }
    }
    bot.place_at(&key, target)
}

fn walk_one_safe(bot: &mut Bot, target: BlockPos) {
    let goal = mid(target);
    for _ in 0..18 {
        if bot.cell() == target {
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

/// 走入并右键触发传送门方块，直到切换到目标维度 `want_dim`。
pub(crate) fn walk_into_portal(
    bot: &mut Bot,
    portal: BlockPos,
    want_dim: &str,
) -> Result<(), Stuck> {
    let target = mid(portal);
    for _ in 0..80 {
        if in_dim(bot, want_dim) {
            return Ok(());
        }
        let mouse_delta = bot.turn_to(target).0;
        let dist = bot.feet().distance(target);
        let mut inp = FrameInput {
            mouse_delta,
            use_pressed: dist < 4.5,
            ..FrameInput::default()
        };
        inp.movement.forward = if dist > 0.4 { 1.0 } else { 0.0 };
        bot.tick(inp);
        if in_dim(bot, want_dim) {
            return Ok(());
        }
    }
    Err(format!("未能通过传送门进入 {want_dim}"))
}
