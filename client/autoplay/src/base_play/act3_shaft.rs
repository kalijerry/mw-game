//! 第三幕辅助：定位终境圣所南侧螺旋竖井入口并沿 8 格阶梯安全下行至密室。

use super::common::{find_loaded_blocks, solid_block_under};
use crate::bot::{Bot, Stuck};
use crate::path::mid;
use mw_world::{BlockPos, Coord};

/// 沿终境圣所南侧螺旋阶梯竖井安全下行至 `y = 25` 密室入口。
pub(super) fn descend_sanctum_shaft(bot: &mut Bot) -> Result<(), Stuck> {
    // 找已载入的高处 sanctum_brick（井口 4 角柱位于最高层 rim_y），精确确定竖井中心。
    let mut top_bricks = find_loaded_blocks(bot, "base:sanctum_brick", bot.cell(), 28, 35, 110);
    if top_bricks.is_empty() && bot.cell().y < 55 {
        for _ in 0..64 {
            if bot.cell().y >= 66 || !super::mine_nav::climb_one(bot) {
                break;
            }
        }
        top_bricks = find_loaded_blocks(bot, "base:sanctum_brick", bot.cell(), 36, 35, 110);
    }
    if top_bricks.is_empty() {
        return Err(format!(
            "附近已载入区块未找到终境圣所入口竖井（me={:?}）",
            bot.cell()
        ));
    }
    let rim_y = top_bricks.iter().map(|p| p.y).max().unwrap_or(70);
    let rim_bricks: Vec<_> = top_bricks
        .iter()
        .copied()
        .filter(|p| p.y == rim_y)
        .collect();
    let sample = if rim_bricks.len() >= 2 {
        &rim_bricks
    } else {
        &top_bricks
    };
    let min_x = sample.iter().map(|p| p.x).min().unwrap_or(0);
    let max_x = sample.iter().map(|p| p.x).max().unwrap_or(0);
    let min_z = sample.iter().map(|p| p.z).min().unwrap_or(0);
    let max_z = sample.iter().map(|p| p.z).max().unwrap_or(0);
    let shaft_z = if rim_bricks.len() >= 2 {
        (min_z + max_z) / 2
    } else {
        max_z - 2
    };
    let door_y = rim_y - 1;
    let shaft_center = BlockPos::new((min_x + max_x) / 2, door_y, shaft_z);
    // 先抵达竖井南口外侧（dx=0, sz=+3），若低于门洞高度则垫脚爬升至 door_y。
    let outside = BlockPos::new(shaft_center.x, door_y, shaft_center.z + 3);
    let reach_outside = move |_: &Bot, p: BlockPos| {
        (p.x - outside.x).abs() <= 1 && (p.z - outside.z).abs() <= 1 && (p.y - door_y).abs() <= 1
    };
    if bot.go(mid(outside), &reach_outside).is_err() {
        let mut climb_tries = 0u32;
        while bot.cell().y < door_y && climb_tries < 64 {
            if !super::mine_nav::climb_one(bot) {
                break;
            }
            climb_tries += 1;
        }
        let _ = bot.go(mid(outside), &reach_outside);
    }
    // 经南侧门洞 (dx=0, sz=+2, dy=rim_dy+1) 步入竖井内圈。
    let inside = BlockPos::new(shaft_center.x, door_y, shaft_center.z + 1);
    let reach_in = move |_: &Bot, p: BlockPos| {
        (p.x - shaft_center.x).abs() <= 1 && (p.z - shaft_center.z).abs() <= 1
    };
    if bot.go(mid(inside), &reach_in).is_err() {
        let _ = super::act3_sanctum::march_chamber_to(
            bot,
            BlockPos::new(shaft_center.x, door_y, shaft_center.z + 2),
            0.9,
        );
        let _ = super::act3_sanctum::march_chamber_to(bot, inside, 0.9);
    }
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
    let mut best_y = bot.cell().y;
    let mut total_steps = 0u32;
    while bot.cell().y > 26 {
        if bot.late() || total_steps > 240 {
            return Err(format!(
                "沿圣所螺旋竖井下行超时（me={:?} shaft={:?}）",
                bot.cell(),
                shaft_center
            ));
        }
        total_steps += 1;
        let me = bot.cell();
        let next_step = RING
            .iter()
            .filter_map(|&(rx, rz)| {
                let c = BlockPos::new(shaft_center.x + rx, me.y - 1, shaft_center.z + rz);
                let floor = c.offset([0, -1, 0]);
                let adj = (c.x - me.x).abs() <= 1 && (c.z - me.z).abs() <= 1;
                (adj && solid_block_under(bot, floor)
                    && !solid_block_under(bot, c)
                    && !solid_block_under(bot, c.offset([0, 1, 0])))
                .then_some(c)
            })
            .min_by_key(|c| (c.x - me.x).abs() + (c.z - me.z).abs());
        if let Some(next) = next_step {
            super::act1_mine::step_into(bot, next);
        } else {
            let fall = BlockPos::new(shaft_center.x, me.y - 1, shaft_center.z);
            super::act1_mine::step_into(bot, fall);
        }
        if bot.cell().y < best_y {
            best_y = bot.cell().y;
            stuck_count = 0;
        } else {
            stuck_count += 1;
            if stuck_count > 30 {
                return Err(format!(
                    "无法继续沿着圣所螺旋阶梯下行（me={:?} shaft={:?}）",
                    bot.cell(),
                    shaft_center
                ));
            }
        }
    }
    // 从竖井底部出口（-Z 方向）步入密室。
    let doorway = BlockPos::new(shaft_center.x, 25, shaft_center.z - 3);
    if bot.go(mid(doorway), &move |_, p| p.z <= doorway.z).is_err() {
        for dz in [-1, -2, -3] {
            let p = BlockPos::new(shaft_center.x, 25, shaft_center.z + dz);
            let _ = super::act3_sanctum::march_chamber_to(bot, p, 0.8);
        }
    }
    Ok(())
}
