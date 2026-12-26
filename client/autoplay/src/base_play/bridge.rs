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
    let start_dim = bot.game.active_dimension_slug().to_owned();
    for _ in 0..max_steps {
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
            super::mine_nav::climb_one(bot);
            continue;
        }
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
    }
    Ok(())
}

fn place_bridge_floor(
    bot: &mut Bot,
    support: BlockPos,
    dir: [i32; 2],
    start_dim: &str,
) -> Result<(), Stuck> {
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
